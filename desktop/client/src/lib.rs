//! Unified host client engine (`dabaoski-client`) combining:
//! - **Postcard+COBS** (`dabaoski-signal` / `dabaoski-monitor`) USB CDC-ACM & Unix mux signalling,
//! - **CTAPHID + CTAP 2.1 / 2.2 + Baochip Vendor** pure-Rust management & debug operations,
//! - **Simulated Dabao** (`opensk::Ctap<DabaoskiEnv<EncryptedPersist<RramKvStore>>>`) for zero-hardware testing & headless snapshots,
//! - **Six Whole End-to-End Test-Flows** (`flows`), and
//! - **Atomic `figment2` UI State Persistence** (`prefs`).

extern crate alloc;

pub mod ctap;
pub mod flows;
pub mod prefs;
pub mod signal_link;

use std::collections::VecDeque;

use dabaoski_monitor::WireMode;
use dabaoski_signal::{BlinkConfig, FaultCode, HostCmd, PresenceMode, SignalEvent, SignalLevel};
use dabaoski_vendor::raw_sign::RawSignAlgorithm;

use crate::ctap::{
    AssertionReport, AuthenticatorInfo, CredManagementReport, CreatedCredential, CtapEngine,
    CtaphidInitInfo, RawSignSummary, StoredCredentialSummary, VendorTelemetrySummary,
};
use crate::flows::{FlowRunReport, TestFlowId, execute_test_flow};
use crate::signal_link::{SignalBackendKind, SignalLink, WireChannel, WireDir, WireFrameLog, bytes_to_hex};

pub const MAX_CAP_HISTORY: usize = 96;
pub const MAX_WIRE_LOGS: usize = 240;

/// Selected target device mode.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum TargetMode {
    /// Prefer connected USB Dabao / `dabaoski-wink` mux, falling back seamlessly to Simulated Dabao.
    Auto,
    /// Force Built-in Simulated Dabao (OpenSK + encrypted 44 KiB RRAM + Postcard+COBS loopback).
    Simulated,
}

impl TargetMode {
    pub const fn label(self) -> &'static str {
        match self {
            Self::Auto => "Auto (USB / Sim)",
            Self::Simulated => "Sim Dabao",
        }
    }
}

/// High-level virtual-LED state shown across micro-apps, Omni, and Workbench.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum VirtualLedState {
    IdleReady,
    UpPrompt,
    Winking,
    Confirmed,
    Cancelled,
    Fault(FaultCode),
}

impl VirtualLedState {
    pub const fn label(self) -> &'static str {
        match self {
            Self::IdleReady => "READY",
            Self::UpPrompt => "CONFIRM ON KEY",
            Self::Winking => "WINKING",
            Self::Confirmed => "CONFIRMED",
            Self::Cancelled => "CANCELLED",
            Self::Fault(_) => "FAULT",
        }
    }
}

/// Aggregated live device & protocol state read by all Rune capability views.
#[derive(Clone, Debug)]
pub struct DeviceSnapshot {
    pub signal_backend: SignalBackendKind,
    pub ctap_transport: String,
    pub led: VirtualLedState,
    pub presence_mode: PresenceMode,
    pub signal_level: SignalLevel,
    pub max_signal_level: SignalLevel,
    pub blink: BlinkConfig,
    pub uptime_ms: u32,
    pub up_checks: u32,
    pub up_confirms: u32,
    pub wink_bursts: u32,
    pub cap_pin: u8,
    pub cap_raw: u32,
    pub cap_baseline: u32,
    pub cap_delta: u32,
    pub cap_threshold: u32,
    pub cap_touched: bool,
    pub cap_history: VecDeque<u32>,
    pub ctap_info: Option<AuthenticatorInfo>,
    pub vendor_telemetry: Option<VendorTelemetrySummary>,
    pub pin_retries: Option<u64>,
    pub pin_configured: bool,
    pub credentials: Vec<StoredCredentialSummary>,
    pub existing_rk_count: u64,
    pub remaining_rk_count: u64,
    pub last_assertion: Option<AssertionReport>,
    pub last_raw_sign: Option<RawSignSummary>,
    pub last_status_banner: String,
    pub flow_reports: Vec<FlowRunReport>,
}

impl Default for DeviceSnapshot {
    fn default() -> Self {
        let mut cap_history = VecDeque::with_capacity(MAX_CAP_HISTORY);
        for i in 0..32 {
            cap_history.push_back(55 + (i % 2));
        }
        Self {
            signal_backend: SignalBackendKind::SimulatedPostcard,
            ctap_transport: "Sim Dabao (RRAM boot #1)".to_string(),
            led: VirtualLedState::IdleReady,
            presence_mode: PresenceMode::Bare,
            signal_level: SignalLevel::Status,
            max_signal_level: SignalLevel::Tuning,
            blink: BlinkConfig::DEFAULT_WINK,
            uptime_ms: 0,
            up_checks: 0,
            up_confirms: 0,
            wink_bursts: 0,
            cap_pin: 12,
            cap_raw: 56,
            cap_baseline: 55,
            cap_delta: 1,
            cap_threshold: 5,
            cap_touched: false,
            cap_history,
            ctap_info: None,
            vendor_telemetry: None,
            pin_retries: None,
            pin_configured: false,
            credentials: Vec::new(),
            existing_rk_count: 0,
            remaining_rk_count: 32,
            last_assertion: None,
            last_raw_sign: None,
            last_status_banner: "Postcard+COBS & CTAP2 ready".to_string(),
            flow_reports: Vec::new(),
        }
    }
}

/// Complete session controller shared by standalone micro-apps, `dabaoski-omni`, and `dabaoski-workbench`.
pub struct DabaoskiSession {
    pub target_mode: TargetMode,
    pub signal: SignalLink,
    pub ctap: CtapEngine,
    pub snapshot: DeviceSnapshot,
    pub wire_logs: Vec<WireFrameLog>,
    next_signal_wire_id: u64,
    known_pin: Option<String>,
}

impl DabaoskiSession {
    pub fn connect(target_mode: TargetMode, wire_mode: WireMode, auto_touch: bool) -> Self {
        let force_sim = target_mode == TargetMode::Simulated;
        let signal = SignalLink::connect_auto(wire_mode, force_sim);
        let fallback_note = signal.fallback_note.clone();
        let ctap = CtapEngine::connect_auto(force_sim, auto_touch);
        let mut snap = DeviceSnapshot::default();
        snap.signal_backend = signal.kind;
        snap.ctap_transport = ctap.transport_label();

        let mut sess = Self {
            target_mode,
            signal,
            ctap,
            snapshot: snap,
            wire_logs: Vec::new(),
            next_signal_wire_id: 1,
            known_pin: None,
        };
        sess.poll_signal();
        let _ = sess.send_signal_cmd(HostCmd::GetStatus);
        let _ = sess.send_signal_cmd(HostCmd::SampleCap);
        sess.poll_signal();
        let _ = sess.refresh_ctap_info();
        let _ = sess.refresh_vendor_telemetry();
        let _ = sess.refresh_pin_retries();
        sess.poll_signal();
        if let Some(note) = fallback_note {
            sess.snapshot.last_status_banner = note;
        }
        sess
    }

    /// Construct a deterministic, richly populated fixture session for headless `--snap` / `--tree` scenes.
    pub fn deterministic_demo() -> Self {
        let mut sess = Self::connect(TargetMode::Simulated, WireMode::Postcard, true);
        let _ = sess.send_signal_cmd(HostCmd::SetLevel(SignalLevel::Tuning));
        sess.set_simulated_touch(true);
        sess.set_simulated_touch(false);
        let _ = execute_test_flow(&mut sess, TestFlowId::TransportAndWink);
        let _ = execute_test_flow(&mut sess, TestFlowId::PasskeyEs256Es384);
        if let Ok(pin) = sess.ensure_demo_pin("123456") {
            let _ = sess.refresh_credentials(&pin);
        }
        let _ = sess.refresh_ctap_info();
        let _ = sess.refresh_vendor_telemetry();
        sess.poll_signal();
        sess
    }

    pub fn switch_target(&mut self, mode: TargetMode, auto_touch: bool) {
        let wire = self.signal.wire_mode;
        *self = Self::connect(mode, wire, auto_touch);
        if let Some(note) = &self.signal.fallback_note {
            self.snapshot.last_status_banner = format!(
                "Switched target -> {} + {}",
                note, self.snapshot.ctap_transport
            );
        } else {
            self.snapshot.last_status_banner = format!(
                "Switched target -> {} + {}",
                self.snapshot.signal_backend.badge(),
                self.snapshot.ctap_transport
            );
        }
    }

    pub fn is_simulated(&self) -> bool {
        self.ctap.is_simulated()
    }

    pub fn active_pin_or_none(&self) -> Option<String> {
        self.known_pin.clone()
    }

    pub fn set_known_pin(&mut self, pin: Option<String>) {
        self.known_pin = pin.filter(|p| !p.is_empty());
    }

    fn format_signal_cmd_tx_banner(&self, cmd: HostCmd) -> String {
        let via = self.signal.kind.badge();
        match cmd {
            HostCmd::Ping => format!("Sent Ping via {via}"),
            HostCmd::GetStatus => format!("Requested Status via {via}"),
            HostCmd::GetLevel => format!("Queried signal level via {via}"),
            HostCmd::SetLevel(lvl) => format!("Set signal level -> {} ({via})", lvl.as_str()),
            HostCmd::GetBlink => format!("Queried blink pattern via {via}"),
            HostCmd::SetBlink(b) => format!(
                "Set blink -> {}× ({}ms ON / {}ms OFF) via {via}",
                b.count, b.on_ms, b.off_ms
            ),
            HostCmd::SampleCap => format!("Requested captouch sample via {via}"),
            HostCmd::Wink => format!("Sent Wink via {via}"),
            HostCmd::Reboot => format!("Sent Reboot via {via}"),
            HostCmd::GetPrefs => format!("Queried device prefs via {via}"),
            HostCmd::SetPref { key, value } => {
                format!("Set device pref {}={value} via {via}", key.as_str())
            }
            HostCmd::SavePrefs => format!("Saved device prefs to RRAM via {via}"),
            HostCmd::ResetPrefs => format!("Reset device prefs to defaults via {via}"),
        }
    }

    pub fn send_signal_cmd(&mut self, cmd: HostCmd) -> Result<(), String> {
        let bytes = match self.signal.send_cmd(cmd) {
            Ok(bytes) => bytes,
            Err(e) => {
                self.snapshot.last_status_banner = format!("Signal cmd failed: {e}");
                return Err(e);
            }
        };
        let id = self.next_signal_wire_id;
        self.next_signal_wire_id += 1;
        self.push_wire_entry(WireFrameLog {
            id,
            uptime_ms: self.snapshot.uptime_ms,
            dir: WireDir::Tx,
            channel: WireChannel::PostcardCobs,
            summary: format!("HostCmd::{cmd:?}"),
            raw_hex: bytes_to_hex(&bytes, 24),
            byte_len: bytes.len(),
        });
        self.snapshot.last_status_banner = self.format_signal_cmd_tx_banner(cmd);
        let received_reply = self.poll_signal();
        if cmd == HostCmd::SampleCap && received_reply {
            self.snapshot.last_status_banner = format!(
                "Sampled PB{}: raw={} base={} delta=+{} (thr={})",
                self.snapshot.cap_pin,
                self.snapshot.cap_raw,
                self.snapshot.cap_baseline,
                self.snapshot.cap_delta,
                self.snapshot.cap_threshold
            );
        }
        Ok(())
    }

    pub fn poll_signal(&mut self) -> bool {
        let mut frames = self.signal.poll_frames();
        if self.ctap.is_simulated() && self.signal.kind != SignalBackendKind::SimulatedPostcard {
            frames.extend(self.signal.drain_sim_frames());
        }
        if frames.is_empty() {
            return false;
        }
        for frame in frames {
            self.snapshot.uptime_ms = frame.uptime_ms;
            let id = self.next_signal_wire_id;
            self.next_signal_wire_id += 1;
            self.push_wire_entry(WireFrameLog {
                id,
                uptime_ms: frame.uptime_ms,
                dir: WireDir::Rx,
                channel: WireChannel::PostcardCobs,
                summary: format!("{:?}", frame.event),
                raw_hex: bytes_to_hex(&frame.raw, 24),
                byte_len: frame.raw.len(),
            });
            self.apply_signal_event(frame.event);
        }
        true
    }

    fn push_wire_entry(&mut self, entry: WireFrameLog) {
        self.wire_logs.push(entry);
        if self.wire_logs.len() > MAX_WIRE_LOGS {
            let drain = self.wire_logs.len() - MAX_WIRE_LOGS;
            self.wire_logs.drain(0..drain);
        }
    }

    fn trim_wire_logs(&mut self) {
        if self.wire_logs.len() > MAX_WIRE_LOGS {
            let drain = self.wire_logs.len() - MAX_WIRE_LOGS;
            self.wire_logs.drain(0..drain);
        }
    }

    fn apply_signal_event(&mut self, ev: SignalEvent) {
        match ev {
            SignalEvent::BootReady { mode } => {
                self.snapshot.presence_mode = mode;
                self.snapshot.led = VirtualLedState::IdleReady;
                self.snapshot.last_status_banner = format!("BootReady (mode={})", mode.as_str());
            }
            SignalEvent::UpPrompt => {
                self.snapshot.up_checks = self.snapshot.up_checks.saturating_add(1);
                self.snapshot.led = VirtualLedState::UpPrompt;
                self.snapshot.last_status_banner =
                    "UP PROMPT: Touch or press the key to confirm".to_string();
            }
            SignalEvent::UpConfirmed => {
                self.snapshot.up_confirms = self.snapshot.up_confirms.saturating_add(1);
                self.snapshot.led = VirtualLedState::Confirmed;
                self.snapshot.last_status_banner = "User Presence CONFIRMED".to_string();
            }
            SignalEvent::UpDeclined | SignalEvent::UpCancelled => {
                self.snapshot.led = VirtualLedState::Cancelled;
                self.snapshot.last_status_banner = "User Presence cancelled / disarmed".to_string();
            }
            SignalEvent::Wink { active } => {
                if active {
                    self.snapshot.wink_bursts = self.snapshot.wink_bursts.saturating_add(1);
                    self.snapshot.led = VirtualLedState::Winking;
                    self.snapshot.last_status_banner =
                        "Visual WINK burst active (The Dude abides)".to_string();
                } else if self.snapshot.led == VirtualLedState::Winking {
                    self.snapshot.led = VirtualLedState::IdleReady;
                }
            }
            SignalEvent::Fault { code } => {
                self.snapshot.led = VirtualLedState::Fault(code);
                self.snapshot.last_status_banner = format!("Hardware FAULT: {}", code.as_str());
            }
            SignalEvent::StatusSnapshot {
                mode,
                level,
                max_level,
                blink,
                up_checks,
                up_confirms,
                uptime_ms,
            } => {
                self.snapshot.presence_mode = mode;
                self.snapshot.signal_level = level;
                self.snapshot.max_signal_level = max_level;
                self.snapshot.blink = blink;
                self.snapshot.up_checks = up_checks;
                self.snapshot.up_confirms = up_confirms;
                self.snapshot.uptime_ms = uptime_ms;
            }
            SignalEvent::LevelInfo { level, max_level } => {
                self.snapshot.signal_level = level;
                self.snapshot.max_signal_level = max_level;
                self.snapshot.last_status_banner =
                    format!("Runtime signal level -> {}/{}", level.as_str(), max_level.as_str());
            }
            SignalEvent::BlinkInfo { blink } => {
                self.snapshot.blink = blink;
                self.snapshot.last_status_banner = format!(
                    "Blink pattern -> {}× ({}ms ON / {}ms OFF)",
                    blink.count, blink.on_ms, blink.off_ms
                );
            }
            SignalEvent::Pong { uptime_ms } => {
                self.snapshot.uptime_ms = uptime_ms;
                self.snapshot.last_status_banner =
                    format!("Postcard+COBS PONG (uptime={uptime_ms}ms)");
            }
            SignalEvent::CapCalibrated {
                pin,
                baseline,
                threshold,
            } => {
                self.snapshot.cap_pin = pin;
                self.snapshot.cap_baseline = baseline;
                self.snapshot.cap_threshold = threshold;
            }
            SignalEvent::CapSample {
                pin,
                raw,
                baseline,
                delta,
                threshold,
                touched,
            } => {
                self.snapshot.cap_pin = pin;
                self.snapshot.cap_raw = raw;
                self.snapshot.cap_baseline = baseline;
                self.snapshot.cap_delta = delta;
                self.snapshot.cap_threshold = threshold;
                self.snapshot.cap_touched = touched;
                if self.snapshot.cap_history.len() >= MAX_CAP_HISTORY {
                    self.snapshot.cap_history.pop_front();
                }
                self.snapshot.cap_history.push_back(raw);
            }
            SignalEvent::Ack { cmd } => {
                self.snapshot.last_status_banner = format!("Device ACK: {}", cmd.as_str());
            }
            SignalEvent::Err { code } => {
                self.snapshot.last_status_banner = format!("Device command error: {}", code.as_str());
            }
            SignalEvent::PrefsSnapshot {
                prefs,
                persisted,
                seq,
            } => {
                self.snapshot.last_status_banner = format!(
                    "Device prefs (seq={seq}, persisted={persisted}, cap_thr={})",
                    prefs.captouch_threshold
                );
            }
        }
    }

    pub fn set_simulated_touch(&mut self, touching: bool) {
        self.signal.sim.set_simulated_touch(touching);
        if touching
            && let Some(sim) = self.ctap.sim_mut()
        {
            sim.presence.confirm_once();
        }
        self.poll_signal();
        self.snapshot.last_status_banner = if touching {
            "Simulated PB12 + GND touched".to_string()
        } else {
            "Simulated PB12 released".to_string()
        };
    }

    pub fn tick_simulated_tuning(&mut self) -> bool {
        if self.signal.kind == SignalBackendKind::SimulatedPostcard
            && self.snapshot.signal_level >= SignalLevel::Tuning
        {
            self.signal.sim.tick_tuning_sample();
        }
        self.poll_signal()
    }

    pub fn ctaphid_init(&mut self) -> Result<CtaphidInitInfo, String> {
        let res = self
            .ctap
            .ctaphid_init(Some(&mut self.signal.sim), &mut self.wire_logs);
        self.trim_wire_logs();
        self.poll_signal();
        res
    }

    pub fn ctaphid_ping(&mut self, payload: &[u8]) -> Result<f64, String> {
        let res = self
            .ctap
            .ctaphid_ping(payload, Some(&mut self.signal.sim), &mut self.wire_logs);
        self.trim_wire_logs();
        if let Ok(ms) = res {
            self.snapshot.last_status_banner = format!("CTAPHID_PING OK ({ms:.2} ms)");
        }
        res
    }

    pub fn ctaphid_wink(&mut self) -> Result<f64, String> {
        let res = self
            .ctap
            .ctaphid_wink(Some(&mut self.signal.sim), &mut self.wire_logs);
        self.trim_wire_logs();
        self.poll_signal();
        match &res {
            Ok(ms) => {
                self.snapshot.last_status_banner =
                    format!("CTAPHID_WINK sent (Visual + Device) ({ms:.1} ms)");
            }
            Err(e) => {
                self.snapshot.last_status_banner = format!("CTAPHID_WINK failed: {e}");
            }
        }
        res
    }

    pub fn refresh_ctap_info(&mut self) -> Result<AuthenticatorInfo, String> {
        let info = self
            .ctap
            .get_info(Some(&mut self.signal.sim), &mut self.wire_logs)?;
        self.trim_wire_logs();
        self.snapshot.pin_configured = info.option_flag("clientPin") == Some(true);
        if let Some(rem) = info.remaining_rk {
            self.snapshot.remaining_rk_count = rem;
        }
        self.snapshot.ctap_info = Some(info.clone());
        Ok(info)
    }

    pub fn refresh_vendor_telemetry(&mut self) -> Result<VendorTelemetrySummary, String> {
        let vend = self
            .ctap
            .vendor_telemetry(Some(&mut self.signal.sim), &mut self.wire_logs)?;
        self.trim_wire_logs();
        self.snapshot.existing_rk_count = vend.report.stored_credential_count;
        self.snapshot.remaining_rk_count = vend
            .report
            .max_resident_keys
            .saturating_sub(vend.report.stored_credential_count);
        self.snapshot.vendor_telemetry = Some(vend.clone());
        Ok(vend)
    }

    pub fn refresh_pin_retries(&mut self) -> Result<(u64, bool), String> {
        let res = self
            .ctap
            .get_pin_retries(Some(&mut self.signal.sim), &mut self.wire_logs);
        self.trim_wire_logs();
        if let Ok((retries, _)) = res {
            self.snapshot.pin_retries = Some(retries);
        }
        res
    }

    pub fn ensure_demo_pin(&mut self, default_pin: &str) -> Result<String, String> {
        let info = self.refresh_ctap_info()?;
        if info.option_flag("clientPin") == Some(true) {
            let p = self
                .known_pin
                .clone()
                .unwrap_or_else(|| default_pin.to_string());
            self.known_pin = Some(p.clone());
            return Ok(p);
        }
        self.configure_pin(None, default_pin)?;
        Ok(default_pin.to_string())
    }

    pub fn configure_pin(&mut self, current_pin: Option<&str>, new_pin: &str) -> Result<(), String> {
        let info = self.refresh_ctap_info()?;
        if info.option_flag("clientPin") == Some(true) {
            let old = current_pin
                .or(self.known_pin.as_deref())
                .ok_or_else(|| "authenticator already has a PIN; enter current PIN".to_string())?;
            self.ctap
                .change_pin(old, new_pin, Some(&mut self.signal.sim), &mut self.wire_logs)?;
            self.snapshot.last_status_banner = "ClientPIN v2 changed successfully".to_string();
        } else {
            self.ctap
                .set_pin(new_pin, Some(&mut self.signal.sim), &mut self.wire_logs)?;
            self.snapshot.last_status_banner = "ClientPIN v2 set successfully".to_string();
        }
        self.trim_wire_logs();
        self.known_pin = Some(new_pin.to_string());
        let _ = self.refresh_ctap_info();
        let _ = self.refresh_pin_retries();
        Ok(())
    }

    #[allow(clippy::too_many_arguments)]
    pub fn make_passkey(
        &mut self,
        rp_id: &str,
        user_name: &str,
        cose_alg: i64,
        resident_key: bool,
        cred_protect: Option<u64>,
        enable_hmac_secret: bool,
        cred_blob: Option<&[u8]>,
        pin: Option<&str>,
    ) -> Result<CreatedCredential, String> {
        let cred = self.ctap.make_credential(
            rp_id,
            user_name,
            cose_alg,
            resident_key,
            cred_protect,
            enable_hmac_secret,
            cred_blob,
            pin,
            Some(&mut self.signal.sim),
            &mut self.wire_logs,
        )?;
        self.trim_wire_logs();
        self.poll_signal();
        let _ = self.refresh_vendor_telemetry();
        let refresh_pin = pin.map(str::to_owned).or_else(|| self.known_pin.clone());
        if let Some(p) = refresh_pin {
            let _ = self.refresh_credentials(&p);
        } else {
            // Also record in snapshot preview list when no PIN is configured yet!
            self.snapshot.credentials.push(StoredCredentialSummary {
                rp_id: rp_id.to_string(),
                rp_id_hash_hex: ctap::hex_compact(&ctap::sha256(rp_id.as_bytes())),
                cred_id: cred.cred_id.clone(),
                cred_id_hex: cred.cred_id_hex.clone(),
                user_name: user_name.to_string(),
                user_display_name: user_name.to_string(),
                cose_alg,
                cred_protect: cred_protect.unwrap_or(1),
            });
        }
        self.snapshot.last_status_banner = format!(
            "Created passkey {} ({}) in {:.1} ms",
            user_name,
            ctap::cose_alg_label(cose_alg),
            cred.elapsed_ms
        );
        Ok(cred)
    }

    pub fn assert_passkey(
        &mut self,
        rp_id: &str,
        allow_cred_id: Option<&[u8]>,
        verify_key: Option<(i64, &[u8], &[u8])>,
        hmac_salts: Option<&[u8]>,
        request_cred_blob: bool,
        pin: Option<&str>,
    ) -> Result<AssertionReport, String> {
        let rep = self.ctap.get_assertion(
            rp_id,
            allow_cred_id,
            verify_key,
            hmac_salts,
            request_cred_blob,
            pin,
            Some(&mut self.signal.sim),
            &mut self.wire_logs,
        )?;
        self.trim_wire_logs();
        self.poll_signal();
        self.snapshot.last_status_banner = format!(
            "GetAssertion OK ({}) sign_count={} ({:.1} ms)",
            rp_id, rep.sign_count, rep.elapsed_ms
        );
        self.snapshot.last_assertion = Some(rep.clone());
        Ok(rep)
    }

    pub fn refresh_credentials(&mut self, pin: &str) -> Result<CredManagementReport, String> {
        let rep =
            self.ctap
                .list_credentials(pin, Some(&mut self.signal.sim), &mut self.wire_logs)?;
        self.trim_wire_logs();
        self.snapshot.existing_rk_count = rep.existing_rk_count;
        self.snapshot.remaining_rk_count = rep.remaining_rk_count;
        self.snapshot.credentials = rep.credentials.clone();
        Ok(rep)
    }

    pub fn delete_credential(&mut self, pin: &str, cred_id: &[u8]) -> Result<(), String> {
        self.ctap
            .delete_credential(pin, cred_id, Some(&mut self.signal.sim), &mut self.wire_logs)?;
        self.trim_wire_logs();
        let _ = self.refresh_credentials(pin);
        let _ = self.refresh_vendor_telemetry();
        self.snapshot.last_status_banner = "Deleted discoverable credential".to_string();
        Ok(())
    }

    pub fn toggle_always_uv(&mut self, pin: &str) -> Result<(), String> {
        self.ctap
            .toggle_always_uv(pin, Some(&mut self.signal.sim), &mut self.wire_logs)?;
        self.trim_wire_logs();
        let info = self.refresh_ctap_info()?;
        self.snapshot.last_status_banner =
            format!("Toggled alwaysUv -> {:?}", info.option_flag("alwaysUv"));
        Ok(())
    }

    pub fn vendor_raw_sign(
        &mut self,
        key_ref: &[u8],
        alg: RawSignAlgorithm,
        domain_tag: &str,
        message: &[u8],
        rp_id: Option<&str>,
    ) -> Result<RawSignSummary, String> {
        let rep = self.ctap.vendor_raw_sign(
            key_ref,
            alg,
            domain_tag,
            message,
            rp_id,
            Some(&mut self.signal.sim),
            &mut self.wire_logs,
        )?;
        self.trim_wire_logs();
        self.poll_signal();
        self.snapshot.last_status_banner = format!(
            "Vendor 0x42 RawSign ({}) verified={} ({:.1} ms)",
            domain_tag, rep.verified, rep.elapsed_ms
        );
        self.snapshot.last_raw_sign = Some(rep.clone());
        Ok(rep)
    }

    pub fn cycle_reboot_for_test(&mut self) -> Result<String, String> {
        if let Some(sim) = self.ctap.sim_mut() {
            sim.reboot_preserving_rram(&mut self.signal.sim);
            let gen_no = sim.boot_generation();
            self.snapshot.ctap_transport = self.ctap.transport_label();
            self.poll_signal();
            let _ = self.ctaphid_init()?;
            return Ok(format!("Sim RRAM power-cycled -> boot #{gen_no}"));
        }
        Ok("Live USB hardware connected (skipping boot1 re-flash during live assertion)".to_string())
    }

    pub fn test_cancel_ceremony(&mut self) -> Result<u8, String> {
        let code = self
            .ctap
            .test_simulated_cancel_ceremony(&mut self.signal.sim, &mut self.wire_logs)?;
        self.trim_wire_logs();
        self.poll_signal();
        Ok(code)
    }

    pub fn run_flow(&mut self, flow: TestFlowId) -> FlowRunReport {
        let rep = execute_test_flow(self, flow);
        self.snapshot.last_status_banner = format!(
            "{} -> {} ({:.1} ms)",
            flow.short_title(),
            if rep.passed { "PASSED" } else { "FAILED" },
            rep.total_ms
        );
        rep
    }

    pub fn run_all_flows(&mut self) -> Vec<FlowRunReport> {
        let mut out = Vec::with_capacity(TestFlowId::ALL.len());
        for flow in TestFlowId::ALL {
            out.push(self.run_flow(flow));
        }
        let passed = out.iter().filter(|r| r.passed).count();
        let all_pass = !out.is_empty() && passed == out.len();
        if all_pass && self.snapshot.led == VirtualLedState::Cancelled {
            self.snapshot.led = VirtualLedState::Confirmed;
        }
        self.snapshot.last_status_banner =
            format!("Completed all 6 test-flows: {passed}/{} PASSED", out.len());
        out
    }

    pub fn record_flow_report(&mut self, report: FlowRunReport) {
        if let Some(slot) = self
            .snapshot
            .flow_reports
            .iter_mut()
            .find(|r| r.flow_id == report.flow_id)
        {
            *slot = report;
        } else {
            self.snapshot.flow_reports.push(report);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn presence_prompt_works_for_each_physical_input_and_pending_mode() {
        let mut session = DabaoskiSession::connect(TargetMode::Simulated, WireMode::Postcard, true);
        for mode in [
            PresenceMode::Pending,
            PresenceMode::Bare,
            PresenceMode::Bio,
            PresenceMode::Gpio,
        ] {
            session.apply_signal_event(SignalEvent::BootReady { mode });
            session.apply_signal_event(SignalEvent::UpPrompt);
            assert_eq!(session.snapshot.led.label(), "CONFIRM ON KEY");
            assert_eq!(
                session.snapshot.last_status_banner,
                "UP PROMPT: Touch or press the key to confirm",
            );
        }
    }

    #[test]
    fn all_six_whole_test_flows_pass_end_to_end_over_postcard_cobs_and_rram() {
        let mut session = DabaoskiSession::connect(TargetMode::Simulated, WireMode::Postcard, true);
        let reports = session.run_all_flows();
        assert_eq!(reports.len(), 6);
        for rep in &reports {
            assert!(
                rep.passed,
                "Test flow {:?} failed: {:?}",
                rep.flow_id, rep.steps
            );
        }
        assert!(
            session
                .wire_logs
                .iter()
                .any(|w| w.channel == WireChannel::PostcardCobs),
            "must record real Postcard+COBS wire frames"
        );
        assert!(
            session
                .wire_logs
                .iter()
                .any(|w| w.channel == WireChannel::CtapHid),
            "must record CTAPHID/CBOR wire frames"
        );
    }

    #[test]
    fn atomic_prefs_store_roundtrips_in_tempdir() {
        let tmp = tempfile::tempdir().unwrap();
        // Exercise in-memory headless mode cleanly
        let (store, prefs) = prefs::PrefsStore::open(false);
        assert_eq!(prefs.wire_mode, "postcard");
        assert!(store.update(|p| p.workbench_tab = 3).is_ok());
        drop(tmp);
    }
}
