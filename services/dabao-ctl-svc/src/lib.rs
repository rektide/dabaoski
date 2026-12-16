//! Lightweight scalar Xous IPC client for `dabao-ctl-svc` (`_dabao ctl bus_`).
//!
//! When imported with `default-features = false`, this client links **zero**
//! `usb-bao1x`, **zero** `dabaoski-signal`, **zero** `postcard`, and **zero**
//! `rkyv` serialization glue into callers.
//!
//! All emit calls are strictly non-blocking (`try_send_message`) and connect
//! lazily via non-blocking `XousNames::request_connection`, guaranteeing:
//! 1. Zero startup ordering deadlocks (strict DAG).
//! 2. Peer services keep working normally even if `dabao-ctl-svc` is omitted
//!    from a production `apps.uf2`.
//! 3. A stalled USB host can never stall physical UP, crypto, or storage.

pub use dabao_platform_ipc::ctl::{
    CtlCallbackOpcode, CtlOpcode, FaultKind, PresenceModeCode, SERVER_NAME_DABAO_CTL, UpEventKind,
    pack_cap_sample_arg1,
};
pub use dabao_platform_ipc::{pack_sid_words, unpack_sid_words};

use xous::{CID, Message, SID};

/// Non-blocking, lazily-connected scalar client for `dabao-ctl-svc`.
#[derive(Debug, Default)]
pub struct DabaoCtlClient {
    conn: Option<CID>,
}

impl DabaoCtlClient {
    /// Construct a lazily-connected client without touching `xous-names` yet.
    pub const fn new_lazy() -> Self {
        Self { conn: None }
    }

    /// Attempt an immediate non-blocking connection to `dabao-ctl-svc`.
    /// Returns a client whether or not the bus is already registered.
    pub fn try_connect(xns: &xous_names::XousNames) -> Self {
        let conn = xns.request_connection(SERVER_NAME_DABAO_CTL).ok();
        Self { conn }
    }

    /// Returns `true` if a connection to `dabao-ctl-svc` is currently cached.
    pub const fn is_connected(&self) -> bool {
        self.conn.is_some()
    }

    /// Ensure we hold a live `CID` to `dabao-ctl-svc` using a non-blocking
    /// `xous-names` lookup.
    pub fn ensure_connected(&mut self) -> Option<CID> {
        if let Some(cid) = self.conn {
            return Some(cid);
        }
        let xns = xous_names::XousNames::new().ok()?;
        let cid = xns.request_connection(SERVER_NAME_DABAO_CTL).ok()?;
        self.conn = Some(cid);
        Some(cid)
    }

    fn send_scalar_nb(&mut self, op: CtlOpcode, a1: usize, a2: usize, a3: usize, a4: usize) -> bool {
        let Some(cid) = self.ensure_connected() else {
            return false;
        };
        let msg = Message::new_scalar(op as usize, a1, a2, a3, a4);
        match xous::try_send_message(cid, msg) {
            Ok(_) => true,
            Err(xous::Error::ServerNotFound | xous::Error::ProcessTerminated) => {
                self.conn = None;
                false
            }
            Err(_) => false,
        }
    }

    /// Register a local unprivileged presence-sensor tuning callback `SID`.
    pub fn register_presence_listener(&mut self, sid: SID) -> bool {
        let [a1, a2, a3, a4] = pack_sid_words(sid.to_array());
        self.send_scalar_nb(CtlOpcode::RegisterPresenceListener, a1, a2, a3, a4)
    }

    /// Register a local indicator callback `SID` for `SetBlinkConfig` / `TriggerWinkBurst`.
    pub fn register_indicator_listener(&mut self, sid: SID) -> bool {
        let [a1, a2, a3, a4] = pack_sid_words(sid.to_array());
        self.send_scalar_nb(CtlOpcode::RegisterIndicatorListener, a1, a2, a3, a4)
    }

    /// Emit `BootReady { mode }`.
    pub fn emit_boot_ready(&mut self, mode: PresenceModeCode) {
        let _ = self.send_scalar_nb(CtlOpcode::EmitBootReady, mode as usize, 0, 0, 0);
    }

    /// Emit a user-presence lifecycle transition (`Prompt`, `Confirmed`, `Declined`, `Cancelled`).
    pub fn emit_up_event(&mut self, kind: UpEventKind) {
        let _ = self.send_scalar_nb(CtlOpcode::EmitUpEvent, kind as usize, 0, 0, 0);
    }

    /// Emit a visual identification (`Wink`) state transition.
    pub fn emit_wink(&mut self, active: bool) {
        let _ = self.send_scalar_nb(CtlOpcode::EmitWink, usize::from(active), 0, 0, 0);
    }

    /// Emit a hardware or service fault code.
    pub fn emit_fault(&mut self, fault: FaultKind) {
        let _ = self.send_scalar_nb(CtlOpcode::EmitFault, fault as usize, 0, 0, 0);
    }

    /// Emit one-shot captouch boot calibration parameters.
    pub fn emit_cap_calibrated(&mut self, pin: u8, baseline: u32, threshold: u32) {
        let _ = self.send_scalar_nb(
            CtlOpcode::EmitCapCalibrated,
            pin as usize,
            baseline as usize,
            threshold as usize,
            0,
        );
    }

    /// Emit a captouch sample (either periodic stream or forced host-requested reply).
    pub fn emit_cap_sample(
        &mut self,
        forced: bool,
        pin: u8,
        raw: u32,
        baseline: u32,
        threshold: u32,
        touched: bool,
    ) {
        let op = if forced {
            CtlOpcode::EmitCapSampleForced
        } else {
            CtlOpcode::EmitCapSample
        };
        let _ = self.send_scalar_nb(
            op,
            pack_cap_sample_arg1(pin, touched),
            raw as usize,
            baseline as usize,
            threshold as usize,
        );
    }

    /// Reply that captouch sampling is unavailable on the current hardware backend.
    pub fn emit_cap_unavailable(&mut self) {
        let _ = self.send_scalar_nb(CtlOpcode::EmitCapUnavailable, 0, 0, 0, 0);
    }

    /// Emit an observed FIDO `CTAPHID_KEEPALIVE` frame.
    pub fn emit_ctap_keepalive(&mut self, cid_be: u32, status: u8, counter: u32) {
        let _ = self.send_scalar_nb(
            CtlOpcode::EmitCtapKeepalive,
            cid_be as usize,
            status as usize,
            counter as usize,
            0,
        );
    }

    /// Emit a non-PII protocol operation milestone.
    pub fn emit_ctap_op(&mut self, op: usize, status: usize, detail_a: usize, detail_b: usize) {
        let _ = self.send_scalar_nb(CtlOpcode::EmitCtapOp, op, status, detail_a, detail_b);
    }

    /// Emit a generic non-PII 4-word scalar telemetry event from any Dabao service.
    pub fn emit_custom_scalar(
        &mut self,
        source_id: usize,
        event_kind: usize,
        val_a: usize,
        val_b: usize,
    ) {
        let _ = self.send_scalar_nb(
            CtlOpcode::EmitCustomScalar,
            source_id,
            event_kind,
            val_a,
            val_b,
        );
    }
}
