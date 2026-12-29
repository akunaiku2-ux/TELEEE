#![forbid(unsafe_code)]

//! Update cursor types and gap policy primitives for G2/G3.

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct UpdateCursor {
    pub pts: i32,
    pub qts: i32,
    pub seq: i32,
    pub date: i32,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum UpdatePolicy {
    Strict,
    Adaptive,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum UpdateError {
    OutOfOrder,
    Gap,
}

impl UpdatePolicy {
    pub const fn difference_needed(
        self,
        previous: UpdateCursor,
        next: UpdateCursor,
    ) -> Result<bool, UpdateError> {
        if next.pts < previous.pts || next.qts < previous.qts || next.seq < previous.seq {
            return Err(UpdateError::OutOfOrder);
        }
        let pts_gap = next.pts > previous.pts.saturating_add(1);
        let qts_gap = next.qts > previous.qts.saturating_add(1);
        let gap = pts_gap || qts_gap;
        match self {
            Self::Strict if gap => Err(UpdateError::Gap),
            Self::Strict | Self::Adaptive => Ok(gap),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gap_and_regression_are_distinguished() -> Result<(), UpdateError> {
        let previous = UpdateCursor {
            pts: 4,
            qts: 8,
            seq: 2,
            date: 10,
        };
        let next = UpdateCursor {
            pts: 6,
            qts: 8,
            seq: 2,
            date: 11,
        };
        assert!(UpdatePolicy::Adaptive.difference_needed(previous, next)?);
        assert_eq!(
            UpdatePolicy::Strict.difference_needed(previous, next),
            Err(UpdateError::Gap)
        );
        let older = UpdateCursor {
            pts: 3,
            qts: 8,
            seq: 2,
            date: 9,
        };
        assert_eq!(
            UpdatePolicy::Adaptive.difference_needed(previous, older),
            Err(UpdateError::OutOfOrder)
        );
        Ok(())
    }
}
