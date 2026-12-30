#![forbid(unsafe_code)]

//! Range-reading contracts for the later loopback streaming server.
//!
//! G0 implements checked range arithmetic only. No socket is bound and no
//! token or file descriptor is exposed yet.

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct RangeSpec {
    offset: u64,
    length: usize,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum StreamError {
    Overflow,
    Empty,
    TooLarge,
    NotImplemented {
        operation: &'static str,
        target_wave: &'static str,
    },
    Integrity,
}

impl StreamError {
    pub const fn message(self) -> &'static str {
        match self {
            Self::Overflow => "byte range overflow",
            Self::Empty => "empty byte range",
            Self::TooLarge => "byte range exceeds the configured bound",
            Self::NotImplemented { .. } => "streaming server is not implemented",
            Self::Integrity => "stream integrity check failed",
        }
    }
}

impl RangeSpec {
    pub const MAX_READ_AHEAD: usize = 1024 * 1024;

    pub fn new(offset: u64, length: usize) -> Result<Self, StreamError> {
        if length == 0 {
            return Err(StreamError::Empty);
        }
        if length > Self::MAX_READ_AHEAD {
            return Err(StreamError::TooLarge);
        }
        let length_u64 = u64::try_from(length).map_err(|_| StreamError::Overflow)?;
        offset
            .checked_add(length_u64)
            .ok_or(StreamError::Overflow)?;
        Ok(Self { offset, length })
    }

    pub const fn offset(self) -> u64 {
        self.offset
    }

    pub const fn length(self) -> usize {
        self.length
    }

    pub const fn end_exclusive(self) -> u64 {
        // Construction checks the addition and the u64 conversion.
        self.offset + self.length as u64
    }
}

/// Returns an explicit G2 target instead of pretending that a socket exists.
pub fn stream_not_implemented() -> Result<(), StreamError> {
    Err(StreamError::NotImplemented {
        operation: "loopback range server",
        target_wave: "G2",
    })
}

/// Implemented by the G2 range reader; no implementation is claimed in G0.
pub trait RangeReader {
    fn read_at(&mut self, spec: RangeSpec, output: &mut [u8]) -> Result<usize, StreamError>;
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ReadAheadBudget {
    capacity: usize,
    available: usize,
}

impl ReadAheadBudget {
    pub const fn new(capacity: usize) -> Self {
        let capacity = if capacity > RangeSpec::MAX_READ_AHEAD {
            RangeSpec::MAX_READ_AHEAD
        } else {
            capacity
        };
        Self {
            capacity,
            available: capacity,
        }
    }

    pub fn take(&mut self, amount: usize) -> bool {
        let Some(next) = self.available.checked_sub(amount) else {
            return false;
        };
        self.available = next;
        true
    }

    pub fn release(&mut self, amount: usize) {
        self.available = self.available.saturating_add(amount).min(self.capacity);
    }

    pub const fn available(self) -> usize {
        self.available
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ranges_are_checked_and_bounded() -> Result<(), StreamError> {
        let range = RangeSpec::new(10, 20)?;
        assert_eq!(range.end_exclusive(), 30);
        assert_eq!(RangeSpec::new(u64::MAX, 2), Err(StreamError::Overflow));
        assert_eq!(RangeSpec::new(0, 0), Err(StreamError::Empty));
        assert_eq!(
            RangeSpec::new(0, RangeSpec::MAX_READ_AHEAD + 1),
            Err(StreamError::TooLarge)
        );
        Ok(())
    }

    #[test]
    fn streaming_stub_has_operation_and_target_wave() {
        assert_eq!(
            stream_not_implemented(),
            Err(StreamError::NotImplemented {
                operation: "loopback range server",
                target_wave: "G2",
            })
        );
    }

    #[test]
    fn read_ahead_never_exceeds_capacity() {
        let mut budget = ReadAheadBudget::new(8);
        assert!(budget.take(5));
        assert!(!budget.take(4));
        budget.release(20);
        assert_eq!(budget.available(), 8);
    }
}
