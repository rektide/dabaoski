//! User Presence (UP) and LED wink primitives for `baosk`.

#![cfg_attr(not(feature = "std"), no_std)]

pub mod api;

/// Result of polling a physical user-presence input.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(usize)]
pub enum PresenceOutcome {
    /// User has not yet interacted.
    Pending = 0,
    /// User confirmed presence (button press / captouch).
    Confirmed = 1,
    /// User explicitly declined.
    Declined = 2,
}

impl TryFrom<usize> for PresenceOutcome {
    type Error = usize;

    fn try_from(value: usize) -> Result<Self, Self::Error> {
        match value {
            0 => Ok(Self::Pending),
            1 => Ok(Self::Confirmed),
            2 => Ok(Self::Declined),
            other => Err(other),
        }
    }
}

/// Hardware-independent user-presence & wink interface.
///
/// Implemented over Xous IPC by `baosk-presence-svc`'s client library on Dabao,
/// or by [`AutoAcceptPresence`] in host tests.
pub trait PresenceProvider {
    /// Prepare hardware for a presence check (e.g. start LED prompt blink).
    fn begin_check(&mut self) {}

    /// Poll the physical input non-blockingly.
    fn poll_presence(&mut self) -> PresenceOutcome;

    /// Clean up after a presence check (e.g. turn off prompt LED).
    fn end_check(&mut self) {}

    /// Toggle visual identification (CTAPHID_WINK).
    fn set_wink(&mut self, _active: bool) {}
}

/// Host/bring-up presence provider that immediately confirms presence.
///
/// NEVER use in production firmware!
#[derive(Clone, Copy, Debug, Default)]
pub struct AutoAcceptPresence;

impl PresenceProvider for AutoAcceptPresence {
    fn poll_presence(&mut self) -> PresenceOutcome {
        PresenceOutcome::Confirmed
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn presence_outcome_encoding() {
        assert_eq!(PresenceOutcome::try_from(0), Ok(PresenceOutcome::Pending));
        assert_eq!(PresenceOutcome::try_from(1), Ok(PresenceOutcome::Confirmed));
        assert_eq!(PresenceOutcome::try_from(2), Ok(PresenceOutcome::Declined));
        assert_eq!(PresenceOutcome::try_from(9), Err(9));
    }
}
