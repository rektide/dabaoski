//! `baosk-presence-svc` — Xous server owning Dabao button/captouch & wink LED.
//!
//! Uses [`PresenceStateMachine`] over [`baosk_presence::PresenceHardware`] and
//! pushes asynchronous scalar [`PresenceEvent`] notifications directly to a
//! registered client's local Xous callback server SID (eliminating IPC polling).

use baosk_presence::api::{
    PRESENCE_EVENT_OPCODE, PresenceEvent, PresenceOpcode, SERVER_NAME_BAOSK_PRESENCE,
    decode_sid_words,
};
use baosk_presence::{PendingHardware, PresenceStateMachine};
use xous::{CID, Message};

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
            log::warn!("baosk-presence-svc: listener disconnected ({err:?}); clearing registration");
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
    log::info!("baosk-presence-svc starting (PID {})", xous::process::id());

    let xns = xous_names::XousNames::new().expect("failed to connect to xous-names");

    // Cap connections at 1 so only `baosk-ctap-svc` can drive presence/wink state.
    let sid = xns
        .register_name(SERVER_NAME_BAOSK_PRESENCE, Some(1))
        .expect("failed to register baosk-presence-svc");

    // TODO(baosk-xqj.2): Plug physical Dabao GPIO button / BIO captouch + WS2812
    // LED implementation of `baosk_presence::PresenceHardware` in place of
    // `PendingHardware::new()`, and have its IRQ/watcher thread push internal
    // `PRESENCE_EVENT_OPCODE` scalars to `sid`.
    let mut state = PresenceStateMachine::new(PendingHardware::new());
    let mut listener_cid: Option<CID> = None;

    loop {
        let msg = xous::receive_message(sid).expect("receive_message failed");

        // Internal hardware interrupt / watcher notification routed into the server loop.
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
