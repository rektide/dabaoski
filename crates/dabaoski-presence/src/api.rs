//! Xous IPC contract for `dabaoski-presence-svc`.

use crate::PresenceOutcome;

/// XousNames server registration string for the user-presence & LED service.
///
/// Registered with `max_conns = Some(1)` so only `dabaoski-ctap-svc` can request
/// presence confirmations or drive authenticator LED states.
pub const SERVER_NAME_DABAOSKI_PRESENCE: &str = "_baosk user presence_";

/// Scalar message ID pushed from `dabaoski-presence-svc` to a registered client's
/// local Xous callback server SID whenever physical user presence resolves
/// (ASCII `"PREV"`).
///
/// Carried as a non-blocking scalar message:
/// - `id` = [`PRESENCE_EVENT_OPCODE`]
/// - `arg1` = [`PresenceOutcome`] as `usize` (`Confirmed = 1` or `Declined = 2`)
pub const PRESENCE_EVENT_OPCODE: usize = 0x5052_4556;

/// Xous IPC opcodes handled by `dabaoski-presence-svc`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(usize)]
pub enum PresenceOpcode {
    /// Arm user-presence input and activate prompt LED indication.
    BeginCheck = 0,
    /// Fallback non-blocking poll for confirmation/decline (returns encoded [`PresenceOutcome`]).
    Poll = 1,
    /// Disarm user-presence input and return LED to idle state.
    EndCheck = 2,
    /// Trigger or clear CTAPHID_WINK visual identification (`arg1 = 1` on, `0` off).
    SetWink = 3,
    /// Register a client local Xous callback server SID (`arg1..=arg4` = 4x `u32` SID words)
    /// so `dabaoski-presence-svc` pushes asynchronous scalar [`PresenceEvent`] notifications
    /// with message ID [`PRESENCE_EVENT_OPCODE`] without polling.
    RegisterListener = 4,
}

impl TryFrom<usize> for PresenceOpcode {
    type Error = usize;

    fn try_from(value: usize) -> Result<Self, Self::Error> {
        match value {
            0 => Ok(Self::BeginCheck),
            1 => Ok(Self::Poll),
            2 => Ok(Self::EndCheck),
            3 => Ok(Self::SetWink),
            4 => Ok(Self::RegisterListener),
            other => Err(other),
        }
    }
}

/// Asynchronous scalar notification sent by `dabaoski-presence-svc` to a registered
/// client local Xous server SID under opcode [`PRESENCE_EVENT_OPCODE`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PresenceEvent {
    pub outcome: PresenceOutcome,
}

impl PresenceEvent {
    /// Construct a presence notification carrying `outcome`.
    pub const fn new(outcome: PresenceOutcome) -> Self {
        Self { outcome }
    }

    /// Encode this event into the `arg1` scalar word for [`PRESENCE_EVENT_OPCODE`].
    pub const fn to_scalar_arg(self) -> usize {
        self.outcome as usize
    }

    /// Decode a `(msg_id, arg1)` scalar pair received on the client's local event SID.
    ///
    /// Returns `None` if `msg_id != PRESENCE_EVENT_OPCODE`, `Some(Ok(event))` if
    /// decoded cleanly, or `Some(Err(arg1))` if the outcome payload is unrecognized.
    pub fn from_scalar(msg_id: usize, arg1: usize) -> Option<Result<Self, usize>> {
        if msg_id != PRESENCE_EVENT_OPCODE {
            return None;
        }
        Some(PresenceOutcome::try_from(arg1).map(|outcome| Self { outcome }))
    }
}

/// Pack a 128-bit Xous `SID` (`[u32; 4]`) into the 4 scalar arguments of
/// [`PresenceOpcode::RegisterListener`].
pub const fn encode_sid_words(words: [u32; 4]) -> [usize; 4] {
    [
        words[0] as usize,
        words[1] as usize,
        words[2] as usize,
        words[3] as usize,
    ]
}

/// Unpack the 4 scalar arguments of [`PresenceOpcode::RegisterListener`] back
/// into a 128-bit Xous `SID` word array (`[u32; 4]`).
pub const fn decode_sid_words(args: [usize; 4]) -> [u32; 4] {
    [
        args[0] as u32,
        args[1] as u32,
        args[2] as u32,
        args[3] as u32,
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn presence_opcodes_roundtrip() {
        for raw in 0..=4 {
            let op = PresenceOpcode::try_from(raw).unwrap();
            assert_eq!(op as usize, raw);
        }
        assert_eq!(PresenceOpcode::try_from(5), Err(5));
    }

    #[test]
    fn presence_event_scalar_roundtrip() {
        for outcome in [
            PresenceOutcome::Pending,
            PresenceOutcome::Confirmed,
            PresenceOutcome::Declined,
        ] {
            let ev = PresenceEvent::new(outcome);
            let decoded = PresenceEvent::from_scalar(PRESENCE_EVENT_OPCODE, ev.to_scalar_arg());
            assert_eq!(decoded, Some(Ok(ev)));
        }

        // Unrelated message IDs are ignored.
        assert_eq!(PresenceEvent::from_scalar(0x1234, 1), None);
        // Unknown outcome payload reports the invalid raw word.
        assert_eq!(
            PresenceEvent::from_scalar(PRESENCE_EVENT_OPCODE, 99),
            Some(Err(99))
        );
    }

    #[test]
    fn sid_words_scalar_roundtrip() {
        let words = [0x1234_5678, 0x9ABC_DEF0, 0xDEAD_BEEF, 0xCAFE_BABE];
        let encoded = encode_sid_words(words);
        assert_eq!(decode_sid_words(encoded), words);
    }
}
