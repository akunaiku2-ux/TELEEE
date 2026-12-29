#![forbid(unsafe_code)]

//! Lamport ordering and device-trust state primitives for signed sync.

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct LamportClock(u64);

impl LamportClock {
    pub fn tick(&mut self) -> Result<u64, TrustError> {
        self.0 = self.0.checked_add(1).ok_or(TrustError::ClockOverflow)?;
        Ok(self.0)
    }

    pub fn observe(&mut self, remote: u64) -> Result<u64, TrustError> {
        self.0 = self
            .0
            .max(remote)
            .checked_add(1)
            .ok_or(TrustError::ClockOverflow)?;
        Ok(self.0)
    }

    pub const fn get(self) -> u64 {
        self.0
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum DeviceTrust {
    Unknown,
    VerificationRequested,
    WaitingVerification,
    Trusted,
    Revoked,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum TrustError {
    InvalidTransition,
    RevokedDeviceCannotReturn,
    ClockOverflow,
}

impl DeviceTrust {
    pub const fn can_transition(self, next: Self) -> bool {
        use DeviceTrust::{Revoked, Trusted, Unknown, VerificationRequested, WaitingVerification};
        match (self, next) {
            (Unknown, VerificationRequested) => true,
            (VerificationRequested, WaitingVerification) => true,
            (WaitingVerification, Trusted) => true,
            (WaitingVerification, Revoked) => true,
            (Trusted, Revoked) => true,
            (Revoked, Revoked) => true,
            _ => false,
        }
    }

    pub const fn transition(self, next: Self) -> Result<Self, TrustError> {
        if matches!((self, next), (DeviceTrust::Revoked, DeviceTrust::Trusted)) {
            return Err(TrustError::RevokedDeviceCannotReturn);
        }
        if self.can_transition(next) {
            Ok(next)
        } else {
            Err(TrustError::InvalidTransition)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clock_and_revocation_are_monotonic() -> Result<(), TrustError> {
        let mut clock = LamportClock::default();
        assert_eq!(clock.tick()?, 1);
        assert_eq!(clock.observe(20)?, 21);
        let requested = DeviceTrust::Unknown.transition(DeviceTrust::VerificationRequested)?;
        let waiting = requested.transition(DeviceTrust::WaitingVerification)?;
        let trusted = waiting.transition(DeviceTrust::Trusted)?;
        let revoked = trusted.transition(DeviceTrust::Revoked)?;
        assert_eq!(
            revoked.transition(DeviceTrust::Trusted),
            Err(TrustError::RevokedDeviceCannotReturn)
        );
        Ok(())
    }
}
