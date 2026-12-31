#![forbid(unsafe_code)]

//! Bounded Sans-I/O plans for reviewing pending requests after a disconnect.
//!
//! The planner borrows a [`RequestTracker`] and never mutates it. It does not
//! open a connection, perform a random_id lookup, allocate a msg_id/seq_no,
//! authorize a retry, or send a packet. `ResendRequired` is therefore a plan for
//! the caller, not permission by itself: the caller must still use
//! `RequestTracker::authorize_retry`, obtain fresh headers from the session
//! owner, perform the send, and record it with `mark_sent`.
//!
//! Non-idempotent requests with no reconciliation result always produce a
//! `ReconcileRandomId` action, even when their attempt budget is exhausted.
//! This fail-closed ordering prevents a write that may already have been applied
//! by the server from being declared failed without first checking its stable
//! random_id. A `Found` result produces `HoldForAnswer`; only `NotFound` can
//! produce a resend plan, and only while attempts remain.

extern crate alloc;

use alloc::vec::Vec;
use core::fmt;

use crate::request::{
    RandomIdReconciliation, RequestError, RequestKind, RequestRecord, RequestStatus, RequestTracker,
};

/// One caller-owned action in a disconnect review.
///
/// `random_id` is retained for non-idempotent requests so the caller can use
/// the same value for lookup/retry. Its `Debug` representation is redacted.
#[derive(Clone, Copy, Eq, PartialEq)]
pub enum ReconciliationAction {
    /// The request is still queued and needs its initial caller-owned send.
    SendInitial {
        request_id: u64,
        random_id: Option<i64>,
    },
    /// The caller may authorize and perform a retry with fresh headers.
    ResendRequired {
        request_id: u64,
        random_id: Option<i64>,
    },
    /// The caller must look up the retained random_id at the server.
    ReconcileRandomId { request_id: u64, random_id: i64 },
    /// The original write was found; wait for/reconcile its answer, do not resend.
    HoldForAnswer { request_id: u64 },
    /// The caller may mark the request failed; no retry is permitted.
    RetryExhausted { request_id: u64 },
}

impl ReconciliationAction {
    pub fn request_id(&self) -> u64 {
        match self {
            Self::SendInitial { request_id, .. }
            | Self::ResendRequired { request_id, .. }
            | Self::ReconcileRandomId { request_id, .. }
            | Self::HoldForAnswer { request_id }
            | Self::RetryExhausted { request_id } => *request_id,
        }
    }

    /// Returns the stable random_id when the action needs one. It is `None` for
    /// idempotent actions and for actions that only require a terminal decision.
    pub fn random_id(&self) -> Option<i64> {
        match self {
            Self::SendInitial { random_id, .. } | Self::ResendRequired { random_id, .. } => {
                *random_id
            }
            Self::ReconcileRandomId { random_id, .. } => Some(*random_id),
            Self::HoldForAnswer { .. } | Self::RetryExhausted { .. } => None,
        }
    }
}

impl fmt::Debug for ReconciliationAction {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::SendInitial {
                request_id,
                random_id: _,
            } => f
                .debug_struct("SendInitial")
                .field("request_id", request_id)
                .field("random_id", &"REDACTED")
                .finish(),
            Self::ResendRequired {
                request_id,
                random_id: _,
            } => f
                .debug_struct("ResendRequired")
                .field("request_id", request_id)
                .field("random_id", &"REDACTED")
                .finish(),
            Self::ReconcileRandomId {
                request_id,
                random_id: _,
            } => f
                .debug_struct("ReconcileRandomId")
                .field("request_id", request_id)
                .field("random_id", &"REDACTED")
                .finish(),
            Self::HoldForAnswer { request_id } => f
                .debug_struct("HoldForAnswer")
                .field("request_id", request_id)
                .finish(),
            Self::RetryExhausted { request_id } => f
                .debug_struct("RetryExhausted")
                .field("request_id", request_id)
                .finish(),
        }
    }
}

/// A deterministic, bounded review of all pending requests in one session.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ReconciliationPlan {
    session_id: i64,
    actions: Vec<ReconciliationAction>,
    pending: usize,
}

impl ReconciliationPlan {
    pub const fn session_id(&self) -> i64 {
        self.session_id
    }

    pub fn actions(&self) -> &[ReconciliationAction] {
        &self.actions
    }

    pub fn len(&self) -> usize {
        self.actions.len()
    }

    pub fn is_empty(&self) -> bool {
        self.actions.is_empty()
    }

    /// Total nonterminal requests in the tracker, including actions not emitted
    /// because the caller's action bound was reached.
    pub const fn pending_len(&self) -> usize {
        self.pending
    }

    /// Number of pending requests not represented in this bounded plan.
    pub fn remaining_pending(&self) -> usize {
        self.pending.saturating_sub(self.actions.len())
    }

    pub fn truncated(&self) -> bool {
        self.remaining_pending() != 0
    }
}

/// Builds a read-only disconnect review for exactly one session.
///
/// Actions retain tracker insertion order. `max_actions` bounds both the output
/// allocation and the number of emitted actions; `remaining_pending` lets the
/// caller continue with a later explicit review. No action is executed here.
pub fn plan_disconnect(
    tracker: &RequestTracker,
    connection_session_id: i64,
    max_actions: usize,
) -> Result<ReconciliationPlan, RequestError> {
    if connection_session_id == 0 {
        return Err(RequestError::InvalidSession);
    }
    if max_actions == 0 {
        return Err(RequestError::InvalidConfiguration);
    }
    if connection_session_id != tracker.session_id() {
        return Err(RequestError::SessionMismatch);
    }

    let pending = tracker.pending_len();
    let mut actions = Vec::new();
    actions
        .try_reserve(max_actions.min(pending))
        .map_err(|_| RequestError::AllocationFailed)?;
    for record in tracker.pending_requests() {
        if actions.len() >= max_actions {
            break;
        }
        actions.push(action_for(record, tracker.max_attempts())?);
    }
    Ok(ReconciliationPlan {
        session_id: tracker.session_id(),
        actions,
        pending,
    })
}

fn action_for(
    record: &RequestRecord,
    max_attempts: u8,
) -> Result<ReconciliationAction, RequestError> {
    let request_id = record.request_id();
    let kind = record.kind();
    let random_id = record.random_id();
    match (kind, random_id) {
        (RequestKind::Idempotent, Some(_)) | (RequestKind::NonIdempotent(_), None) => {
            return Err(RequestError::InvalidConfiguration);
        }
        _ => {}
    }

    match record.status() {
        RequestStatus::Queued => {
            if record.attempts() != 0 || record.msg_id().is_some() || record.seqno().is_some() {
                return Err(RequestError::InvalidStatusTransition);
            }
            Ok(ReconciliationAction::SendInitial {
                request_id,
                random_id,
            })
        }
        RequestStatus::Sent | RequestStatus::Acked => {
            if record.attempts() == 0 || record.msg_id().is_none() || record.seqno().is_none() {
                return Err(RequestError::InvalidStatusTransition);
            }
            if kind.is_idempotent() {
                if record.attempts() >= max_attempts {
                    return Ok(ReconciliationAction::RetryExhausted { request_id });
                }
                return Ok(ReconciliationAction::ResendRequired {
                    request_id,
                    random_id: None,
                });
            }

            // The enqueue invariant makes this unreachable, but keep the
            // planner fail-closed if that invariant is ever changed.
            let random_id = random_id.ok_or(RequestError::InvalidConfiguration)?;
            match record.reconciliation() {
                Some(RandomIdReconciliation::Found) => {
                    Ok(ReconciliationAction::HoldForAnswer { request_id })
                }
                None => Ok(ReconciliationAction::ReconcileRandomId {
                    request_id,
                    random_id,
                }),
                Some(RandomIdReconciliation::NotFound) => {
                    if record.attempts() >= max_attempts {
                        Ok(ReconciliationAction::RetryExhausted { request_id })
                    } else {
                        Ok(ReconciliationAction::ResendRequired {
                            request_id,
                            random_id: Some(random_id),
                        })
                    }
                }
            }
        }
        _ => Err(RequestError::InvalidStatusTransition),
    }
}

#[cfg(test)]
mod tests {
    use super::{ReconciliationAction, plan_disconnect};
    use crate::request::{
        RandomIdReconciliation, RequestError, RequestKind, RequestRecord, RequestStatus,
        RequestTracker, WriteOperation,
    };

    #[test]
    fn idempotent_disconnect_emits_only_a_plan_not_authorization() -> Result<(), RequestError> {
        let mut tracker = RequestTracker::new(42, 2)?;
        tracker.enqueue(1, 42, RequestKind::Idempotent, None)?;
        tracker.mark_sent(1, 42, 100, 1, None)?;

        let plan = plan_disconnect(&tracker, 42, 8)?;
        assert_eq!(
            plan.actions(),
            &[ReconciliationAction::ResendRequired {
                request_id: 1,
                random_id: None,
            }]
        );
        assert_eq!(
            tracker.get(1).map(RequestRecord::status),
            Some(RequestStatus::Sent)
        );
        assert_eq!(
            tracker.mark_sent(1, 42, 104, 3, None),
            Err(RequestError::RetryNotAuthorized)
        );
        Ok(())
    }

    #[test]
    fn non_idempotent_requires_lookup_then_uses_the_same_random_id() -> Result<(), RequestError> {
        let mut tracker = RequestTracker::new(42, 3)?;
        tracker.enqueue(
            2,
            42,
            RequestKind::NonIdempotent(WriteOperation::SendMessage),
            Some(77),
        )?;
        let initial = plan_disconnect(&tracker, 42, 8)?;
        assert_eq!(
            initial.actions(),
            &[ReconciliationAction::SendInitial {
                request_id: 2,
                random_id: Some(77),
            }]
        );
        tracker.mark_sent(2, 42, 100, 1, Some(77))?;

        let plan = plan_disconnect(&tracker, 42, 8)?;
        assert_eq!(
            plan.actions(),
            &[ReconciliationAction::ReconcileRandomId {
                request_id: 2,
                random_id: 77,
            }]
        );
        let debug = alloc::format!("{:?}", plan.actions()[0]);
        assert!(!debug.contains("77"));

        tracker.confirm_random_id_reconciliation(2, 77, RandomIdReconciliation::NotFound)?;
        let plan = plan_disconnect(&tracker, 42, 8)?;
        assert_eq!(
            plan.actions(),
            &[ReconciliationAction::ResendRequired {
                request_id: 2,
                random_id: Some(77),
            }]
        );

        tracker.confirm_random_id_reconciliation(2, 77, RandomIdReconciliation::Found)?;
        let plan = plan_disconnect(&tracker, 42, 8)?;
        assert_eq!(
            plan.actions(),
            &[ReconciliationAction::HoldForAnswer { request_id: 2 }]
        );
        Ok(())
    }

    #[test]
    fn queued_terminal_and_exhausted_requests_are_distinguished() -> Result<(), RequestError> {
        let mut tracker = RequestTracker::new(42, 1)?;
        tracker.enqueue(1, 42, RequestKind::Idempotent, None)?;
        tracker.enqueue(2, 42, RequestKind::Idempotent, None)?;
        tracker.mark_sent(2, 42, 100, 1, None)?;

        let plan = plan_disconnect(&tracker, 42, 8)?;
        assert_eq!(
            plan.actions(),
            &[
                ReconciliationAction::SendInitial {
                    request_id: 1,
                    random_id: None,
                },
                ReconciliationAction::RetryExhausted { request_id: 2 },
            ]
        );

        tracker.mark_cancelled(1)?;
        tracker.mark_failed(2)?;
        assert!(plan_disconnect(&tracker, 42, 8)?.is_empty());
        Ok(())
    }

    #[test]
    fn unreconciled_write_is_checked_even_when_budget_is_exhausted() -> Result<(), RequestError> {
        let mut tracker = RequestTracker::new(42, 1)?;
        tracker.enqueue(
            3,
            42,
            RequestKind::NonIdempotent(WriteOperation::ForwardMessages),
            Some(88),
        )?;
        tracker.mark_sent(3, 42, 100, 1, Some(88))?;

        let plan = plan_disconnect(&tracker, 42, 8)?;
        assert_eq!(
            plan.actions(),
            &[ReconciliationAction::ReconcileRandomId {
                request_id: 3,
                random_id: 88,
            }]
        );
        tracker.confirm_random_id_reconciliation(3, 88, RandomIdReconciliation::NotFound)?;
        assert_eq!(
            plan_disconnect(&tracker, 42, 8)?.actions(),
            &[ReconciliationAction::RetryExhausted { request_id: 3 }]
        );
        tracker.confirm_random_id_reconciliation(3, 88, RandomIdReconciliation::Found)?;
        assert_eq!(
            plan_disconnect(&tracker, 42, 8)?.actions(),
            &[ReconciliationAction::HoldForAnswer { request_id: 3 }]
        );
        Ok(())
    }

    #[test]
    fn acked_and_reviewed_other_writes_follow_the_same_policy() -> Result<(), RequestError> {
        let mut tracker = RequestTracker::new(42, 2)?;
        tracker.enqueue(4, 42, RequestKind::Idempotent, None)?;
        tracker.mark_sent(4, 42, 100, 1, None)?;
        tracker.mark_acked(4)?;
        tracker.enqueue(
            5,
            42,
            RequestKind::NonIdempotent(WriteOperation::Other),
            Some(99),
        )?;
        tracker.mark_sent(5, 42, 104, 3, Some(99))?;

        let plan = plan_disconnect(&tracker, 42, 8)?;
        assert_eq!(
            plan.actions(),
            &[
                ReconciliationAction::ResendRequired {
                    request_id: 4,
                    random_id: None,
                },
                ReconciliationAction::ReconcileRandomId {
                    request_id: 5,
                    random_id: 99,
                },
            ]
        );

        tracker.mark_answered(4)?;
        tracker.mark_cancelled(5)?;
        assert!(plan_disconnect(&tracker, 42, 8)?.is_empty());
        Ok(())
    }

    #[test]
    fn plan_is_session_checked_and_bounded() -> Result<(), RequestError> {
        let mut tracker = RequestTracker::new(42, 2)?;
        tracker.enqueue(1, 42, RequestKind::Idempotent, None)?;
        tracker.enqueue(2, 42, RequestKind::Idempotent, None)?;
        tracker.mark_sent(1, 42, 100, 1, None)?;
        tracker.mark_sent(2, 42, 104, 3, None)?;

        let plan = plan_disconnect(&tracker, 42, 1)?;
        assert_eq!(plan.len(), 1);
        assert_eq!(plan.pending_len(), 2);
        assert_eq!(plan.remaining_pending(), 1);
        assert!(plan.truncated());
        assert_eq!(
            plan_disconnect(&tracker, 41, 1),
            Err(RequestError::SessionMismatch)
        );
        assert_eq!(
            plan_disconnect(&tracker, 42, 0),
            Err(RequestError::InvalidConfiguration)
        );
        assert_eq!(
            plan_disconnect(&tracker, 0, 1),
            Err(RequestError::InvalidSession)
        );
        Ok(())
    }
}
