//! `baosk-presence-svc` — Xous server owning Dabao button/captouch & wink LED.
//!
//! Architecture:
//! - Main IPC thread owns [`PresenceStateMachine`] and handles `PresenceOpcode`
//!   requests from `baosk-ctap-svc` (`max_conns = Some(1)`), pushing non-blocking
//!   scalar [`PresenceEvent`] notifications to the client's registered callback
//!   server `SID`.
//! - A lightweight hardware monitor thread owns the active Dabao hardware
//!   backend (`BarePresenceHardware`, `BioPresenceHardware`,
//!   `GpioPresenceHardware`, `AutoAcceptHardware`, or `PendingHardware`),
//!   sleeps blocked on its private command `SID` while idle, ticks at 20 ms
//!   (`ticktimer`) only when a check, wink, or LED feedback flash is active,
//!   and posts `PRESENCE_EVENT_OPCODE` back to the server `SID` when physical
//!   user presence resolves.

mod hardware;

use baosk_presence::api::{
    PRESENCE_EVENT_OPCODE, PresenceEvent, PresenceOpcode, SERVER_NAME_BAOSK_PRESENCE,
    decode_sid_words,
};
use baosk_presence::{PresenceHardware, PresenceOutcome, PresenceStateMachine};
use xous::{CID, Message, SID};

/// Periodic hardware debounce & LED animation tick interval (50 Hz).
const MONITOR_TICK_MS: usize = 20;

/// Internal scalar opcodes from the server loop to the hardware monitor thread.
#[derive(Clone, Copy)]
#[repr(usize)]
enum HwCmd {
    SetCheckActive = 1,
    SetWink = 2,
    OnOutcome = 3,
}

impl HwCmd {
    fn from_usize(raw: usize) -> Option<Self> {
        match raw {
            1 => Some(Self::SetCheckActive),
            2 => Some(Self::SetWink),
            3 => Some(Self::OnOutcome),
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
                "baosk-presence-svc: failed to deliver hw command {}: {err:?}",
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

fn apply_hw_cmd<H: PresenceHardware>(hw: &mut H, msg: &xous::MessageEnvelope) {
    let Some(s) = msg.body.scalar_message() else {
        return;
    };
    match HwCmd::from_usize(msg.body.id()) {
        Some(HwCmd::SetCheckActive) => hw.set_check_active(s.arg1 != 0),
        Some(HwCmd::SetWink) => hw.set_wink_led(s.arg1 != 0),
        Some(HwCmd::OnOutcome) => {
            if let Ok(outcome) = PresenceOutcome::try_from(s.arg1) {
                hw.on_outcome(outcome);
            }
        }
        None => {
            log::warn!(
                "baosk-presence-svc: monitor ignoring unknown cmd {}",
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
    let server_cid =
        xous::connect(server_sid).expect("failed to connect monitor thread to server SID");
    let tt = ticktimer::Ticktimer::new().expect("failed to connect to ticktimer");

    loop {
        // Sleep completely idle while no check, wink, or feedback flash is active.
        if !hw.needs_ticks() {
            match xous::receive_message(cmd_sid) {
                Ok(msg) => apply_hw_cmd(&mut hw, &msg),
                Err(err) => {
                    log::warn!("baosk-presence-svc: monitor receive_message error: {err:?}");
                    continue;
                }
            }
        }

        // Active loop: drain pending control updates, tick every 20 ms, and
        // forward resolved physical outcomes back to the main server SID.
        while hw.needs_ticks() {
            while let Ok(Some(msg)) = xous::try_receive_message(cmd_sid) {
                apply_hw_cmd(&mut hw, &msg);
            }
            if !hw.needs_ticks() {
                break;
            }

            let _ = tt.sleep_ms(MONITOR_TICK_MS);

            // Re-drain control messages after sleeping so an EndCheck arriving
            // during the 20 ms slice disarms before sampling.
            while let Ok(Some(msg)) = xous::try_receive_message(cmd_sid) {
                apply_hw_cmd(&mut hw, &msg);
            }
            if !hw.needs_ticks() {
                break;
            }

            let outcome = hw.tick();
            if outcome != PresenceOutcome::Pending {
                let ev = PresenceEvent::new(outcome);
                let msg = Message::new_scalar(PRESENCE_EVENT_OPCODE, ev.to_scalar_arg(), 0, 0, 0);
                if let Err(err) = xous::try_send_message(server_cid, msg) {
                    log::warn!(
                        "baosk-presence-svc: monitor failed to post {ev:?} to server: {err:?}"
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
            log::warn!("baosk-presence-svc: listener event queue full, dropping {event:?}");
        }
        Err(err @ (xous::Error::ServerNotFound | xous::Error::ProcessTerminated)) => {
            log::warn!(
                "baosk-presence-svc: listener disconnected ({err:?}); clearing registration"
            );
            if let Some(old_cid) = listener_cid.take() {
                // SAFETY: `old_cid` was exclusively owned by this server loop.
                unsafe {
                    let _ = xous::disconnect(old_cid);
                }
            }
        }
        Err(err) => {
            log::warn!("baosk-presence-svc: failed to push {event:?} to listener: {err:?}");
        }
    }
}

fn main() {
    log_server::init_wait().unwrap();
    log::set_max_level(log::LevelFilter::Info);
    log::info!(
        "baosk-presence-svc starting (PID {}, mode={})",
        xous::process::id(),
        hardware::MODE_NAME
    );

    let xns = xous_names::XousNames::new().expect("failed to connect to xous-names");

    // Cap connections at 1 so only `baosk-ctap-svc` can drive presence/wink state.
    let sid = xns
        .register_name(SERVER_NAME_BAOSK_PRESENCE, Some(1))
        .expect("failed to register baosk-presence-svc");

    let hw_cmd_cid = spawn_hardware_monitor(sid);
    let mut state = PresenceStateMachine::new(MonitorProxy::new(hw_cmd_cid));
    let mut listener_cid: Option<CID> = None;

    loop {
        let msg = xous::receive_message(sid).expect("receive_message failed");

        // Internal hardware monitor notification routed into the server loop.
        if msg.body.id() == PRESENCE_EVENT_OPCODE {
            if let Some(s) = msg.body.scalar_message() {
                match PresenceEvent::from_scalar(msg.body.id(), s.arg1) {
                    Some(Ok(ev)) => {
                        if let Some(notify) = state.on_hardware_event(ev.outcome) {
                            log::info!("baosk-presence-svc: hardware event -> {:?}", notify.outcome);
                            notify_listener(&mut listener_cid, notify);
                        }
                    }
                    Some(Err(raw)) => {
                        log::warn!("baosk-presence-svc: ignoring invalid hardware outcome {raw}");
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
                let immediate = state.begin_check();
                log::info!("baosk-presence-svc: BeginCheck (waiting for physical UP)");
                xous::return_scalar(msg.sender, 0).ok();
                if let Some(ev) = immediate {
                    notify_listener(&mut listener_cid, ev);
                }
            }
            Ok(PresenceOpcode::Poll) => {
                let outcome = state.poll();
                xous::return_scalar(msg.sender, outcome as usize).ok();
            }
            Ok(PresenceOpcode::EndCheck) => {
                state.end_check();
                log::info!("baosk-presence-svc: EndCheck");
                xous::return_scalar(msg.sender, 0).ok();
            }
            Ok(PresenceOpcode::SetWink) => {
                let wink_active = msg
                    .body
                    .scalar_message()
                    .map(|s| s.arg1 != 0)
                    .unwrap_or(false);
                state.set_wink(wink_active);
                log::info!("baosk-presence-svc: SetWink={wink_active}");
                if msg.body.is_blocking() {
                    xous::return_scalar(msg.sender, 0).ok();
                }
            }
            Ok(PresenceOpcode::RegisterListener) => {
                let Some(s) = msg.body.scalar_message() else {
                    log::warn!("baosk-presence-svc: RegisterListener expected scalar message");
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
                        log::info!("baosk-presence-svc: registered local event listener SID");
                        0usize
                    }
                    Err(err) => {
                        log::warn!(
                            "baosk-presence-svc: failed to connect to listener SID: {err:?}"
                        );
                        err as usize
                    }
                };
                if msg.body.is_blocking() {
                    xous::return_scalar(msg.sender, status).ok();
                }
            }
            Err(unknown) => {
                log::warn!("baosk-presence-svc: unknown opcode {unknown}");
                if msg.body.is_blocking() {
                    xous::return_scalar(msg.sender, usize::MAX).ok();
                }
            }
        }
    }
}
