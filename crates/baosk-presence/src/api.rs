//! Xous IPC contract for `baosk-presence-svc`.

/// XousNames server registration string for the user-presence & LED service.
///
/// Registered with `max_conns = Some(1)` so only `baosk-ctap-svc` can request
/// presence confirmations or drive authenticator LED states.
pub const SERVER_NAME_BAOSK_PRESENCE: &str = "_baosk user presence_";

/// Xous IPC opcodes handled by `baosk-presence-svc`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(usize)]
pub enum PresenceOpcode {
    /// Arm user-presence input and activate prompt LED indication.
    BeginCheck = 0,
    /// Non-blocking poll for confirmation/decline (returns encoded `PresenceOutcome`).
    Poll = 1,
    /// Disarm user-presence input and return LED to idle state.
    EndCheck = 2,
    /// Trigger or clear CTAPHID_WINK visual identification (`arg1 = 1` on, `0` off).
    SetWink = 3,
}

impl TryFrom<usize> for PresenceOpcode {
    type Error = usize;

    fn try_from(value: usize) -> Result<Self, Self::Error> {
        match value {
            0 => Ok(Self::BeginCheck),
            1 => Ok(Self::Poll),
            2 => Ok(Self::EndCheck),
            3 => Ok(Self::SetWink),
            other => Err(other),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn presence_opcodes_roundtrip() {
        for raw in 0..=3 {
            let op = PresenceOpcode::try_from(raw).unwrap();
            assert_eq!(op as usize, raw);
        }
        assert_eq!(PresenceOpcode::try_from(4), Err(4));
    }
}
