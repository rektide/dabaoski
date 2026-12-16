//! Lightweight scalar Xous IPC client for `dabao-indicator-svc` (`_dabao indicator_`).
//!
//! Zero `dabaoski-*` coupling, zero `rkyv`, zero `usb-bao1x`, zero `bio-lib` in
//! callers when imported with `default-features = false`. All sends are
//! non-blocking and lazily connected so a missing or busy indicator service
//! never stalls security-critical callers.

pub use dabao_platform_ipc::indicator::{
    IndicatorOpcode, IndicatorOutcome, SERVER_NAME_DABAO_INDICATOR,
};

use xous::{CID, Message};

/// Non-blocking, lazily-connected scalar client for `dabao-indicator-svc`.
#[derive(Debug, Default)]
pub struct DabaoIndicatorClient {
    conn: Option<CID>,
}

impl DabaoIndicatorClient {
    /// Construct a lazily-connected indicator client.
    pub const fn new_lazy() -> Self {
        Self { conn: None }
    }

    /// Attempt an immediate non-blocking connection to `dabao-indicator-svc`.
    pub fn try_connect(xns: &xous_names::XousNames) -> Self {
        let conn = xns.request_connection(SERVER_NAME_DABAO_INDICATOR).ok();
        Self { conn }
    }

    pub fn ensure_connected(&mut self) -> Option<CID> {
        if let Some(cid) = self.conn {
            return Some(cid);
        }
        let xns = xous_names::XousNames::new().ok()?;
        let cid = xns.request_connection(SERVER_NAME_DABAO_INDICATOR).ok()?;
        self.conn = Some(cid);
        Some(cid)
    }

    fn send_scalar_nb(
        &mut self,
        op: IndicatorOpcode,
        a1: usize,
        a2: usize,
        a3: usize,
        a4: usize,
    ) {
        let Some(cid) = self.ensure_connected() else {
            return;
        };
        let msg = Message::new_scalar(op as usize, a1, a2, a3, a4);
        if matches!(
            xous::try_send_message(cid, msg),
            Err(xous::Error::ServerNotFound | xous::Error::ProcessTerminated)
        ) {
            self.conn = None;
        }
    }

    /// Activate or clear the user-presence / action prompt indicator.
    pub fn set_check_active(&mut self, active: bool) {
        self.send_scalar_nb(IndicatorOpcode::SetCheckActive, usize::from(active), 0, 0, 0);
    }

    /// Activate or clear visual identification (`Wink`).
    pub fn set_wink(&mut self, active: bool) {
        self.send_scalar_nb(IndicatorOpcode::SetWink, usize::from(active), 0, 0, 0);
    }

    /// Notify indicator of a resolved prompt outcome (`Confirmed`, `Declined`, `Cancelled`).
    pub fn on_outcome(&mut self, outcome: IndicatorOutcome) {
        self.send_scalar_nb(IndicatorOpcode::OnOutcome, outcome as usize, 0, 0, 0);
    }

    /// Update runtime blink configuration (`count`, `on_ms`, `off_ms`).
    pub fn set_blink_config(&mut self, count: u8, on_ms: u16, off_ms: u16) {
        self.send_scalar_nb(
            IndicatorOpcode::SetBlinkConfig,
            count as usize,
            on_ms as usize,
            off_ms as usize,
            0,
        );
    }

    /// Trigger a finite visual wink burst.
    pub fn trigger_wink_burst(&mut self) {
        self.send_scalar_nb(IndicatorOpcode::TriggerWinkBurst, 0, 0, 0, 0);
    }

    /// Activate or clear the background busy indicator.
    pub fn set_busy(&mut self, active: bool) {
        self.send_scalar_nb(IndicatorOpcode::SetBusy, usize::from(active), 0, 0, 0);
    }

    /// Flash a transient fault indication.
    pub fn set_fault(&mut self, fault_code: usize) {
        self.send_scalar_nb(IndicatorOpcode::SetFault, fault_code, 0, 0, 0);
    }
}
