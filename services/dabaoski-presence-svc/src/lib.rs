//! Client library for `dabaoski-presence-svc` (`_baosk user presence_`).

use dabaoski_presence::api::{PresenceOpcode, SERVER_NAME_DABAOSKI_PRESENCE, encode_sid_words};
use dabaoski_presence::{PresenceOutcome, PresenceProvider};
use xous::{CID, Message, send_message};

/// Xous IPC client for `dabaoski-presence-svc`.
///
/// Supports both event-driven asynchronous notifications via
/// [`PresenceClient::register_listener`] (pushing [`dabaoski_presence::api::PRESENCE_EVENT_OPCODE`]
/// scalars to a client local Xous server SID) and fallback synchronous
/// [`PresenceProvider`] queries.
#[derive(Debug)]
pub struct PresenceClient {
    conn: CID,
}

impl PresenceClient {
    /// Connect to `dabaoski-presence-svc` via `xous-names`.
    pub fn new(xns: &xous_names::XousNames) -> Result<Self, xous::Error> {
        let conn = xns.request_connection_blocking(SERVER_NAME_DABAOSKI_PRESENCE)?;
        Ok(Self { conn })
    }

    /// Register a local Xous callback server `SID` with `dabaoski-presence-svc`
    /// so physical confirmation/decline events are pushed directly as non-blocking
    /// scalar messages (`PRESENCE_EVENT_OPCODE`, `arg1 = PresenceOutcome as usize`).
    pub fn register_listener(&self, sid: xous::SID) -> Result<(), xous::Error> {
        let [a1, a2, a3, a4] = encode_sid_words(sid.to_array());
        match send_message(
            self.conn,
            Message::new_blocking_scalar(
                PresenceOpcode::RegisterListener as usize,
                a1,
                a2,
                a3,
                a4,
            ),
        )? {
            xous::Result::Scalar1(0) => Ok(()),
            xous::Result::Scalar1(err) => Err(xous::Error::from_usize(err)),
            _ => Err(xous::Error::InternalError),
        }
    }

    /// Arm physical user-presence input and activate the prompt indicator.
    pub fn begin_check(&self) {
        let _ = send_message(
            self.conn,
            Message::new_blocking_scalar(PresenceOpcode::BeginCheck as usize, 0, 0, 0, 0),
        );
    }

    /// Fallback non-blocking poll query against `dabaoski-presence-svc`.
    pub fn poll_presence(&self) -> PresenceOutcome {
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

    /// Disarm physical user-presence input and return the prompt indicator to idle.
    pub fn end_check(&self) {
        let _ = send_message(
            self.conn,
            Message::new_blocking_scalar(PresenceOpcode::EndCheck as usize, 0, 0, 0, 0),
        );
    }

    /// Drive or clear visual identification (`CTAPHID_WINK`).
    pub fn set_wink(&self, active: bool) {
        let _ = send_message(
            self.conn,
            Message::new_scalar(PresenceOpcode::SetWink as usize, usize::from(active), 0, 0, 0),
        );
    }
}

impl PresenceProvider for PresenceClient {
    fn begin_check(&mut self) {
        PresenceClient::begin_check(self);
    }

    fn poll_presence(&mut self) -> PresenceOutcome {
        PresenceClient::poll_presence(self)
    }

    fn end_check(&mut self) {
        PresenceClient::end_check(self);
    }

    fn set_wink(&mut self, active: bool) {
        PresenceClient::set_wink(self, active);
    }
}
