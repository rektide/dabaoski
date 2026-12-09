//! `baosk-presence-svc` — Xous server owning Dabao button/captouch & wink LED.

use baosk_presence::PresenceOutcome;
use baosk_presence::api::{PresenceOpcode, SERVER_NAME_BAOSK_PRESENCE};

fn main() {
    log_server::init_wait().unwrap();
    log::set_max_level(log::LevelFilter::Info);
    log::info!("baosk-presence-svc starting (PID {})", xous::process::id());

    let xns = xous_names::XousNames::new().expect("failed to connect to xous-names");

    // Cap connections at 1 so only `baosk-ctap-svc` can drive presence/wink state.
    let sid = xns
        .register_name(SERVER_NAME_BAOSK_PRESENCE, Some(1))
        .expect("failed to register baosk-presence-svc");

    let mut check_active = false;

    loop {
        let msg = xous::receive_message(sid).expect("receive_message failed");
        match PresenceOpcode::try_from(msg.body.id()) {
            Ok(PresenceOpcode::BeginCheck) => {
                check_active = true;
                log::info!("baosk-presence-svc: BeginCheck (waiting for physical UP)");
                xous::return_scalar(msg.sender, 0).ok();
            }
            Ok(PresenceOpcode::Poll) => {
                // TODO(baosk-xqj.2): Read real Dabao GPIO button or BIO captouch here.
                let outcome = if check_active {
                    PresenceOutcome::Pending
                } else {
                    PresenceOutcome::Pending
                };
                xous::return_scalar(msg.sender, outcome as usize).ok();
            }
            Ok(PresenceOpcode::EndCheck) => {
                check_active = false;
                log::info!("baosk-presence-svc: EndCheck");
                xous::return_scalar(msg.sender, 0).ok();
            }
            Ok(PresenceOpcode::SetWink) => {
                let wink_active = msg
                    .body
                    .scalar_message()
                    .map(|s| s.arg1 != 0)
                    .unwrap_or(false);
                log::info!("baosk-presence-svc: SetWink={wink_active}");
                if msg.body.is_blocking() {
                    xous::return_scalar(msg.sender, 0).ok();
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
