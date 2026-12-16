//! Scalar Xous IPC contract for `dabao-ctl-svc` (`_dabao ctl bus_`).
//!
//! `dabao-ctl-svc` is the sole owner of Dabao's USB CDC-ACM serial telemetry
//! and host control channel. Peer services connect lazily (non-blocking) and
//! emit 4-word scalar events via `try_send_message`, guaranteeing that a
//! stalled USB host or missing `dabao-ctl-svc` ELF can never block or deadlock
//! security-critical services.

/// XousNames server registration name for the Dabao telemetry & control bus.
///
/// Registered with `max_conns = None` so any number of peer services can emit
/// non-blocking scalar events without sharing a privileged server SID.
pub const SERVER_NAME_DABAO_CTL: &str = "_dabao ctl bus_";

/// Scalar Xous IPC opcodes accepted by `dabao-ctl-svc`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(usize)]
pub enum CtlOpcode {
    /// Register an unprivileged presence-sensor tuning callback SID
    /// (`arg1..=arg4` = 128-bit Xous SID words).
    ///
    /// Receives ONLY [`CtlCallbackOpcode::SetTuningStream`] and
    /// [`CtlCallbackOpcode::SampleCapNow`] — never privileged UP outcomes.
    RegisterPresenceListener = 1,

    /// Register an indicator callback SID (`arg1..=arg4` = 128-bit Xous SID words).
    ///
    /// Receives [`CtlCallbackOpcode::SetBlinkConfig`] and
    /// [`CtlCallbackOpcode::TriggerWinkBurst`].
    RegisterIndicatorListener = 2,

    /// Emit `BootReady { mode }` (`arg1` = [`PresenceModeCode`] as `usize`).
    EmitBootReady = 16,

    /// Emit a user-presence lifecycle transition (`arg1` = [`UpEventKind`] as `usize`).
    EmitUpEvent = 17,

    /// Emit a visual identification (`Wink`) transition (`arg1` = `0 | 1`).
    EmitWink = 18,

    /// Emit a hardware/service fault (`arg1` = [`FaultKind`] as `usize`).
    EmitFault = 19,

    /// Emit one-shot captouch boot calibration (`arg1` = pin, `arg2` = baseline, `arg3` = threshold).
    EmitCapCalibrated = 20,

    /// Emit periodic captouch tuning sample (`arg1` = packed `(pin, touched)`, `arg2` = raw,
    /// `arg3` = baseline, `arg4` = threshold).
    EmitCapSample = 21,

    /// Emit a direct host-requested captouch sample reply (always sent regardless of active level).
    EmitCapSampleForced = 22,

    /// Reply to a host `SampleCap` request when no captouch sensor is compiled/available.
    EmitCapUnavailable = 23,

    /// Emit an observed FIDO `CTAPHID_KEEPALIVE` frame (`arg1` = big-endian CID u32,
    /// `arg2` = status byte, `arg3` = counter low word).
    EmitCtapKeepalive = 24,

    /// Emit a non-PII protocol operation milestone (`arg1` = op, `arg2` = status, `arg3`, `arg4`).
    EmitCtapOp = 25,

    /// Generic non-PII scalar telemetry event from any Dabao service
    /// (`arg1` = source_id, `arg2` = event_kind, `arg3` = value_a, `arg4` = value_b).
    EmitCustomScalar = 32,
}

impl TryFrom<usize> for CtlOpcode {
    type Error = usize;

    fn try_from(value: usize) -> Result<Self, Self::Error> {
        match value {
            1 => Ok(Self::RegisterPresenceListener),
            2 => Ok(Self::RegisterIndicatorListener),
            16 => Ok(Self::EmitBootReady),
            17 => Ok(Self::EmitUpEvent),
            18 => Ok(Self::EmitWink),
            19 => Ok(Self::EmitFault),
            20 => Ok(Self::EmitCapCalibrated),
            21 => Ok(Self::EmitCapSample),
            22 => Ok(Self::EmitCapSampleForced),
            23 => Ok(Self::EmitCapUnavailable),
            24 => Ok(Self::EmitCtapKeepalive),
            25 => Ok(Self::EmitCtapOp),
            32 => Ok(Self::EmitCustomScalar),
            other => Err(other),
        }
    }
}

/// Scalar callback opcodes pushed by `dabao-ctl-svc` to registered local
/// listener SIDs in peer services (`dabao-indicator-svc`, `dabaoski-presence-svc`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(usize)]
pub enum CtlCallbackOpcode {
    /// Update indicator blink pattern (`arg1` = count, `arg2` = on_ms, `arg3` = off_ms).
    SetBlinkConfig = 0xDC01,
    /// Trigger a finite visual wink burst (`arg1..=arg4` unused).
    TriggerWinkBurst = 0xDC02,
    /// Enable or disable periodic captouch tuning stream (`arg1` = `0 | 1`).
    SetTuningStream = 0xDC03,
    /// Sample captouch immediately and push [`CtlOpcode::EmitCapSampleForced`].
    SampleCapNow = 0xDC04,
    /// Update live captouch threshold and debounce ticks (`arg1` = threshold, `arg2` = debounce_ticks).
    ///
    /// Security: `dabaoski-presence-svc` independently enforces hard clamps
    /// (`threshold.clamp(2, 200)`, `debounce_ticks.clamp(1, 25)`).
    SetCaptouchConfig = 0xDC05,
}

impl TryFrom<usize> for CtlCallbackOpcode {
    type Error = usize;

    fn try_from(value: usize) -> Result<Self, Self::Error> {
        match value {
            0xDC01 => Ok(Self::SetBlinkConfig),
            0xDC02 => Ok(Self::TriggerWinkBurst),
            0xDC03 => Ok(Self::SetTuningStream),
            0xDC04 => Ok(Self::SampleCapNow),
            0xDC05 => Ok(Self::SetCaptouchConfig),
            other => Err(other),
        }
    }
}

/// Typed scalar helper for unprivileged captouch tuning callbacks pushed from
/// `dabao-ctl-svc` to `dabaoski-presence-svc`'s isolated `tuning_sid`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TuningCmd {
    /// Enable or disable periodic captouch tuning stream (`arg1` = `0 | 1`).
    SetTuningStream(bool),
    /// Request an immediate forced captouch sample.
    SampleCapNow,
    /// Push live captouch sensitivity (`arg1` = threshold, `arg2` = debounce_ticks).
    SetCaptouchConfig {
        threshold: u16,
        debounce_ticks: u8,
    },
}

impl TuningCmd {
    /// Encode this tuning callback into `(opcode, arg1, arg2)` scalar registers.
    #[inline]
    pub const fn to_scalar_parts(self) -> (CtlCallbackOpcode, usize, usize) {
        match self {
            Self::SetTuningStream(enabled) => {
                (CtlCallbackOpcode::SetTuningStream, enabled as usize, 0)
            }
            Self::SampleCapNow => (CtlCallbackOpcode::SampleCapNow, 0, 0),
            Self::SetCaptouchConfig {
                threshold,
                debounce_ticks,
            } => (
                CtlCallbackOpcode::SetCaptouchConfig,
                threshold as usize,
                debounce_ticks as usize,
            ),
        }
    }

    /// Decode a received `(opcode, arg1, arg2)` scalar callback on `tuning_sid`.
    #[inline]
    pub fn from_scalar(opcode: usize, arg1: usize, arg2: usize) -> Option<Self> {
        match CtlCallbackOpcode::try_from(opcode).ok()? {
            CtlCallbackOpcode::SetTuningStream => Some(Self::SetTuningStream(arg1 != 0)),
            CtlCallbackOpcode::SampleCapNow => Some(Self::SampleCapNow),
            CtlCallbackOpcode::SetCaptouchConfig => Some(Self::SetCaptouchConfig {
                threshold: arg1.min(u16::MAX as usize) as u16,
                debounce_ticks: arg2.min(u8::MAX as usize) as u8,
            }),
            CtlCallbackOpcode::SetBlinkConfig | CtlCallbackOpcode::TriggerWinkBurst => None,
        }
    }
}

/// Encoded user-presence lifecycle event carried in [`CtlOpcode::EmitUpEvent`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(usize)]
pub enum UpEventKind {
    Prompt = 0,
    Confirmed = 1,
    Declined = 2,
    Cancelled = 3,
}

impl TryFrom<usize> for UpEventKind {
    type Error = usize;

    fn try_from(value: usize) -> Result<Self, Self::Error> {
        match value {
            0 => Ok(Self::Prompt),
            1 => Ok(Self::Confirmed),
            2 => Ok(Self::Declined),
            3 => Ok(Self::Cancelled),
            other => Err(other),
        }
    }
}

/// Encoded hardware/service fault carried in [`CtlOpcode::EmitFault`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(usize)]
pub enum FaultKind {
    CaptouchInitFailed = 0,
    Ws2812InitFailed = 1,
    TrngFault = 2,
    StorageError = 3,
}

impl TryFrom<usize> for FaultKind {
    type Error = usize;

    fn try_from(value: usize) -> Result<Self, Self::Error> {
        match value {
            0 => Ok(Self::CaptouchInitFailed),
            1 => Ok(Self::Ws2812InitFailed),
            2 => Ok(Self::TrngFault),
            3 => Ok(Self::StorageError),
            other => Err(other),
        }
    }
}

/// Encoded physical presence backend carried in [`CtlOpcode::EmitBootReady`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(usize)]
pub enum PresenceModeCode {
    Bare = 0,
    Bio = 1,
    Gpio = 2,
    DevAuto = 3,
    Pending = 4,
}

impl TryFrom<usize> for PresenceModeCode {
    type Error = usize;

    fn try_from(value: usize) -> Result<Self, Self::Error> {
        match value {
            0 => Ok(Self::Bare),
            1 => Ok(Self::Bio),
            2 => Ok(Self::Gpio),
            3 => Ok(Self::DevAuto),
            4 => Ok(Self::Pending),
            other => Err(other),
        }
    }
}

/// Pack `(pin, touched)` into `arg1` of [`CtlOpcode::EmitCapSample`] /
/// [`CtlOpcode::EmitCapSampleForced`].
#[inline]
pub const fn pack_cap_sample_arg1(pin: u8, touched: bool) -> usize {
    ((pin as usize) << 1) | (touched as usize)
}

/// Unpack `arg1` of [`CtlOpcode::EmitCapSample`] back into `(pin, touched)`.
#[inline]
pub const fn unpack_cap_sample_arg1(arg1: usize) -> (u8, bool) {
    let pin = (arg1 >> 1) as u8;
    let touched = (arg1 & 1) != 0;
    (pin, touched)
}

/// Decoded captouch sample payload recovered from 4 scalar registers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DecodedCapSample {
    pub pin: u8,
    pub raw: u32,
    pub baseline: u32,
    pub delta: u32,
    pub threshold: u32,
    pub touched: bool,
}

/// Decode all 4 scalar arguments of [`CtlOpcode::EmitCapSample`] or
/// [`CtlOpcode::EmitCapSampleForced`].
#[inline]
pub const fn decode_cap_sample_args(
    arg1: usize,
    arg2: usize,
    arg3: usize,
    arg4: usize,
) -> DecodedCapSample {
    let (pin, touched) = unpack_cap_sample_arg1(arg1);
    let raw = arg2 as u32;
    let baseline = arg3 as u32;
    let threshold = arg4 as u32;
    let delta = raw.saturating_sub(baseline);
    DecodedCapSample {
        pin,
        raw,
        baseline,
        delta,
        threshold,
        touched,
    }
}

/// Host-testable status & telemetry counters maintained by `dabao-ctl-svc`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CtlTelemetryCounters {
    pub mode: PresenceModeCode,
    pub up_checks: u32,
    pub up_confirms: u32,
    pub up_declines: u32,
    pub up_cancels: u32,
    pub fault_count: u32,
    pub keepalive_count: u32,
    pub ctap_op_count: u32,
    pub custom_event_count: u32,
}

impl CtlTelemetryCounters {
    pub const fn new() -> Self {
        Self {
            mode: PresenceModeCode::Pending,
            up_checks: 0,
            up_confirms: 0,
            up_declines: 0,
            up_cancels: 0,
            fault_count: 0,
            keepalive_count: 0,
            ctap_op_count: 0,
            custom_event_count: 0,
        }
    }

    pub fn record_boot_ready(&mut self, mode: PresenceModeCode) {
        self.mode = mode;
    }

    pub fn record_up_event(&mut self, kind: UpEventKind) {
        match kind {
            UpEventKind::Prompt => self.up_checks = self.up_checks.saturating_add(1),
            UpEventKind::Confirmed => self.up_confirms = self.up_confirms.saturating_add(1),
            UpEventKind::Declined => self.up_declines = self.up_declines.saturating_add(1),
            UpEventKind::Cancelled => self.up_cancels = self.up_cancels.saturating_add(1),
        }
    }

    pub fn record_fault(&mut self) {
        self.fault_count = self.fault_count.saturating_add(1);
    }

    pub fn record_keepalive(&mut self) {
        self.keepalive_count = self.keepalive_count.saturating_add(1);
    }

    pub fn record_ctap_op(&mut self) {
        self.ctap_op_count = self.ctap_op_count.saturating_add(1);
    }

    pub fn record_custom(&mut self) {
        self.custom_event_count = self.custom_event_count.saturating_add(1);
    }
}

impl Default for CtlTelemetryCounters {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ctl_opcodes_and_callbacks_roundtrip() {
        for raw in [1, 2, 16, 17, 18, 19, 20, 21, 22, 23, 24, 25, 32] {
            let op = CtlOpcode::try_from(raw).unwrap();
            assert_eq!(op as usize, raw);
        }
        assert_eq!(CtlOpcode::try_from(0), Err(0));
        assert_eq!(CtlOpcode::try_from(99), Err(99));

        for raw in [0xDC01, 0xDC02, 0xDC03, 0xDC04, 0xDC05] {
            let cb = CtlCallbackOpcode::try_from(raw).unwrap();
            assert_eq!(cb as usize, raw);
        }
        assert_eq!(CtlCallbackOpcode::try_from(0xDC06), Err(0xDC06));

        for cmd in [
            TuningCmd::SetTuningStream(true),
            TuningCmd::SetTuningStream(false),
            TuningCmd::SampleCapNow,
            TuningCmd::SetCaptouchConfig {
                threshold: 12,
                debounce_ticks: 4,
            },
        ] {
            let (op, a1, a2) = cmd.to_scalar_parts();
            assert_eq!(TuningCmd::from_scalar(op as usize, a1, a2), Some(cmd));
        }
        assert_eq!(
            TuningCmd::from_scalar(CtlCallbackOpcode::SetBlinkConfig as usize, 0, 0),
            None
        );
    }

    #[test]
    fn cap_sample_packing_and_delta_saturation() {
        let arg1 = pack_cap_sample_arg1(12, true);
        let sample = decode_cap_sample_args(arg1, 145, 130, 5);
        assert_eq!(
            sample,
            DecodedCapSample {
                pin: 12,
                raw: 145,
                baseline: 130,
                delta: 15,
                threshold: 5,
                touched: true,
            }
        );

        let arg1_low = pack_cap_sample_arg1(1, false);
        let below = decode_cap_sample_args(arg1_low, 95, 100, 5);
        assert_eq!(below.pin, 1);
        assert!(!below.touched);
        assert_eq!(below.delta, 0);
    }

    #[test]
    fn enums_and_counters_track_events() {
        let mut c = CtlTelemetryCounters::new();
        assert_eq!(c.mode, PresenceModeCode::Pending);

        c.record_boot_ready(PresenceModeCode::Bare);
        c.record_up_event(UpEventKind::Prompt);
        c.record_up_event(UpEventKind::Confirmed);
        c.record_up_event(UpEventKind::Prompt);
        c.record_up_event(UpEventKind::Cancelled);
        c.record_fault();
        c.record_keepalive();
        c.record_ctap_op();
        c.record_custom();

        assert_eq!(c.mode, PresenceModeCode::Bare);
        assert_eq!(c.up_checks, 2);
        assert_eq!(c.up_confirms, 1);
        assert_eq!(c.up_cancels, 1);
        assert_eq!(c.fault_count, 1);
        assert_eq!(c.keepalive_count, 1);
        assert_eq!(c.ctap_op_count, 1);
        assert_eq!(c.custom_event_count, 1);

        for raw in 0..=3 {
            assert_eq!(UpEventKind::try_from(raw).unwrap() as usize, raw);
            assert_eq!(FaultKind::try_from(raw).unwrap() as usize, raw);
        }
        for raw in 0..=4 {
            assert_eq!(PresenceModeCode::try_from(raw).unwrap() as usize, raw);
        }
        assert_eq!(UpEventKind::try_from(9), Err(9));
        assert_eq!(FaultKind::try_from(9), Err(9));
        assert_eq!(PresenceModeCode::try_from(9), Err(9));
    }
}
