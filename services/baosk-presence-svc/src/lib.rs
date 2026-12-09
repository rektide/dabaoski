//! Client library for `baosk-presence-svc` (`_baosk user presence_`).

use baosk_presence::api::{PresenceOpcode, SERVER_NAME_BAOSK_PRESENCE};
use baosk_presence::{PresenceOutcome, PresenceProvider};
use xous::{CID, Message, send_message};

/// Xous IPC client implementing [`PresenceProvider`] against `baosk-presence-svc`.
#[derive(Debug)]
pub struct PresenceClient {
    conn: CID,
}

impl PresenceClient {
    /// Connect to `baosk-presence-svc` via `xous-names`.
    pub fn new(xns: &xous_names::XousNames) -> Result<Self, xous::Error> {
        let conn = xns.request_connection_blocking(SERVER_NAME_BAOSK_PRESENCE)?;
        Ok(Self { conn })
    }
}

impl PresenceProvider for PresenceClient {
    fn begin_check(&mut self) {
        let _ = send_message(
            self.conn,
            Message::new_blocking_scalar(PresenceOpcode::BeginCheck as usize, 0, 0, 0, 0),
        );
    }

    fn poll_presence(&mut self) -> PresenceOutcome {
        match send_message(
            self.conn,
            Message::new_blocking_scalar(PresenceOpcode::Poll as usize, 0, 0, 0, 0),
        ) {
            Ok(xous::Result::Scalar1(code)) => {
                PresenceOutcome::try_from(code).unwrap_or(PresenceOutcome::Pending)
            }
            _ => PresenceOutcome::Pending,
        }
    }

    fn end_check(&mut self) {
        let _ = send_message(
            self.conn,
            Message::new_blocking_scalar(PresenceOpcode::EndCheck as usize, 0, 0, 0, 0),
        );
    }

    fn set_wink(&mut self, active: bool) {
        let _ = send_message(
            self.conn,
            Message::new_scalar(PresenceOpcode::SetWink as usize, usize::from(active), 0, 0, 0),
        );
    }
}
