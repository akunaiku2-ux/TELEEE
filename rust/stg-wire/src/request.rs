#![forbid(unsafe_code)]

//! Sans-I/O request lifecycle, idempotency, and bounded retry authorization.
//!
//! This module stores request metadata only. It does not own a body, socket,
//! encryption key, server response, or retransmission queue. `mark_sent` records
//! a send that the caller has already performed; it never sends anything.
//! `authorize_retry` returns a decision and a single-use authorization that the
//! caller must consume by recording the subsequent send with `mark_sent`.
//!
//! Non-idempotent requests retain the caller-supplied (or injected-CSPRNG)
//! `random_id`. The known write operations have explicit variants so they cannot
//! be accidentally enqueued as idempotent. A retry of such a request requires an
//! explicit caller reconciliation through `confirm_random_id_reconciliation`;
//! idempotent requests can be authorized directly. Session replacement is
//! deliberately outside this tracker: after a session change, the caller must
//! reconcile the old requests and create/re-enqueue them in the new session
//! rather than silently migrating them here.

extern crate alloc;

use alloc::vec::Vec;
use core::fmt;

use crate::record::{RandomSource, RandomSourceError};

/// Hard bound for retained request records, including terminal records.
/// Terminal records are retained by default so duplicate request/random IDs
/// cannot be reused accidentally. A caller may explicitly purge only terminal
/// records to make room; active records are never purgeable.
pub const MAX_TRACKED_REQUESTS: usize = 1_024;

/// TL write operations that have caller-visible idempotency semantics.
///
/// `Other` is for a caller-reviewed non-idempotent operation not listed here.
/// It still requires a random_id; it never makes an operation idempotent.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum WriteOperation {
    SendMessage,
    SendMedia,
    ForwardMessages,
    Other,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum RequestKind {
    /// Safe to retry without a server-side random_id reconciliation.
    Idempotent,
    /// Must retain and reconcile the same random_id before any retry.
    NonIdempotent(WriteOperation),
}

impl RequestKind {
    pub const fn requires_random_id(self) -> bool {
        matches!(self, Self::NonIdempotent(_))
    }

    pub const fn is_idempotent(self) -> bool {
        matches!(self, Self::Idempotent)
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum RequestStatus {
    Queued,
    Sent,
    Acked,
    Answered,
    Cancelled,
    Failed,
}

/// The caller's result of looking up a retained random_id at the server.
///
/// `Found` means the original write may already have been applied and must not
/// be blindly retransmitted. `NotFound` permits an explicitly authorized retry
/// with the same random_id. The module does not perform that lookup.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum RandomIdReconciliation {
    Found,
    NotFound,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum RequestError {
    InvalidRequestId,
    InvalidSession,
    SessionMismatch,
    InvalidMessageId,
    InvalidSeqNo,
    InvalidConfiguration,
    DuplicateRequest,
    DuplicateRandomId,
    UnknownRequest,
    TooManyRequests,
    AllocationFailed,
    InvalidStatusTransition,
    RetryLimitExceeded,
    RetryNotAuthorized,
    ReconciliationRequired,
    RandomIdMismatch,
    RandomIdAlreadyPresent,
    ReconciliationConflict,
    RandomSourceFailed,
}

impl fmt::Display for RequestError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let text = match self {
            Self::InvalidRequestId => "request ID must be nonzero",
            Self::InvalidSession => "request session ID must be nonzero",
            Self::SessionMismatch => "request does not belong to this tracker session",
            Self::InvalidMessageId => "request msg_id must be a positive client ID",
            Self::InvalidSeqNo => "request seq_no must be nonnegative",
            Self::InvalidConfiguration => "invalid request tracker configuration",
            Self::DuplicateRequest => "request ID is already tracked",
            Self::DuplicateRandomId => "random_id is already tracked",
            Self::UnknownRequest => "request ID is not tracked",
            Self::TooManyRequests => "request tracker capacity exceeded",
            Self::AllocationFailed => "request tracker allocation failed",
            Self::InvalidStatusTransition => "invalid request status transition",
            Self::RetryLimitExceeded => "request send-attempt budget exhausted",
            Self::RetryNotAuthorized => "retry has not been authorized for this request",
            Self::ReconciliationRequired => {
                "non-idempotent request requires random_id reconciliation"
            }
            Self::RandomIdMismatch => "random_id does not match the retained request",
            Self::RandomIdAlreadyPresent => {
                "random_id was found; do not blindly retransmit the write"
            }
            Self::ReconciliationConflict => "random_id reconciliation outcome cannot be changed",
            Self::RandomSourceFailed => "injected random source failed",
        };
        f.write_str(text)
    }
}

impl From<RandomSourceError> for RequestError {
    fn from(_error: RandomSourceError) -> Self {
        Self::RandomSourceFailed
    }
}

#[derive(Clone, Eq, PartialEq)]
pub struct RequestRecord {
    request_id: u64,
    session_id: i64,
    kind: RequestKind,
    random_id: Option<i64>,
    status: RequestStatus,
    msg_id: Option<i64>,
    seqno: Option<i32>,
    attempts: u8,
    reconciliation: Option<RandomIdReconciliation>,
}

impl RequestRecord {
    pub const fn request_id(&self) -> u64 {
        self.request_id
    }

    pub const fn session_id(&self) -> i64 {
        self.session_id
    }

    pub const fn kind(&self) -> RequestKind {
        self.kind
    }

    pub const fn status(&self) -> RequestStatus {
        self.status
    }

    pub const fn msg_id(&self) -> Option<i64> {
        self.msg_id
    }

    pub const fn seqno(&self) -> Option<i32> {
        self.seqno
    }

    pub const fn attempts(&self) -> u8 {
        self.attempts
    }

    /// Returns the stable random_id used for server-side reconciliation.
    /// It is intentionally redacted from `Debug` output.
    pub const fn random_id(&self) -> Option<i64> {
        self.random_id
    }

    pub const fn reconciliation(&self) -> Option<RandomIdReconciliation> {
        self.reconciliation
    }

    pub fn random_id_reconciled(&self) -> bool {
        self.reconciliation.is_some()
    }
}

impl fmt::Debug for RequestRecord {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("RequestRecord")
            .field("request_id", &self.request_id)
            .field("session_id", &self.session_id)
            .field("kind", &self.kind)
            .field("random_id", &"REDACTED")
            .field("status", &self.status)
            .field("msg_id", &self.msg_id)
            .field("seqno", &self.seqno)
            .field("attempts", &self.attempts)
            .field("reconciliation", &self.reconciliation)
            .finish()
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum RetryDecision {
    /// The caller may perform one explicitly authorized send after obtaining
    /// fresh headers from the session owner.
    Resend,
    /// The caller must reconcile the retained random_id with the server before
    /// any retry can be authorized.
    ReconcileRandomId,
}

pub struct RequestTracker {
    session_id: i64,
    max_attempts: u8,
    requests: Vec<RequestRecord>,
    retry_authorization: Option<u64>,
}

impl RequestTracker {
    /// Crate-private snapshot for the atomic session/RPC response transaction.
    /// This is not a public session-duplication API.
    pub(crate) fn clone_for_rpc_response(&self) -> Self {
        Self {
            session_id: self.session_id,
            max_attempts: self.max_attempts,
            requests: self.requests.clone(),
            retry_authorization: self.retry_authorization,
        }
    }

    pub fn new(session_id: i64, max_attempts: u8) -> Result<Self, RequestError> {
        if session_id == 0 || max_attempts == 0 {
            return Err(RequestError::InvalidConfiguration);
        }
        Ok(Self {
            session_id,
            max_attempts,
            requests: Vec::new(),
            retry_authorization: None,
        })
    }

    pub const fn session_id(&self) -> i64 {
        self.session_id
    }

    pub const fn max_attempts(&self) -> u8 {
        self.max_attempts
    }

    pub fn len(&self) -> usize {
        self.requests.len()
    }

    /// Number of nonterminal requests retained by this tracker.
    pub fn pending_len(&self) -> usize {
        self.requests
            .iter()
            .filter(|request| {
                matches!(
                    request.status,
                    RequestStatus::Queued | RequestStatus::Sent | RequestStatus::Acked
                )
            })
            .count()
    }

    pub fn is_empty(&self) -> bool {
        self.requests.is_empty()
    }

    pub fn get(&self, request_id: u64) -> Option<&RequestRecord> {
        self.requests
            .iter()
            .find(|request| request.request_id == request_id)
    }

    /// All retained records, including terminal records. Callers can use this
    /// bounded view for diagnostics without allocating another collection.
    pub fn requests(&self) -> &[RequestRecord] {
        &self.requests
    }

    /// Nonterminal requests that a disconnect/reconciliation caller must review.
    /// The iterator borrows the tracker and performs no I/O or automatic action.
    pub fn pending_requests(&self) -> impl Iterator<Item = &RequestRecord> + '_ {
        self.requests.iter().filter(|request| {
            matches!(
                request.status,
                RequestStatus::Queued | RequestStatus::Sent | RequestStatus::Acked
            )
        })
    }

    fn validate_new_request(&self, request_id: u64, session_id: i64) -> Result<(), RequestError> {
        if request_id == 0 {
            return Err(RequestError::InvalidRequestId);
        }
        if session_id == 0 {
            return Err(RequestError::InvalidSession);
        }
        if session_id != self.session_id {
            return Err(RequestError::SessionMismatch);
        }
        if self
            .requests
            .iter()
            .any(|request| request.request_id == request_id)
        {
            return Err(RequestError::DuplicateRequest);
        }
        if self.requests.len() >= MAX_TRACKED_REQUESTS {
            return Err(RequestError::TooManyRequests);
        }
        Ok(())
    }

    /// Enqueues a request before any send. Non-idempotent operations require a
    /// random_id supplied by the caller's CSPRNG; idempotent operations must
    /// not carry one. The random_id is retained for the lifetime of the record.
    pub fn enqueue(
        &mut self,
        request_id: u64,
        session_id: i64,
        kind: RequestKind,
        random_id: Option<i64>,
    ) -> Result<(), RequestError> {
        self.validate_new_request(request_id, session_id)?;
        match (kind.requires_random_id(), random_id) {
            (true, None) | (false, Some(_)) => {
                return Err(RequestError::InvalidConfiguration);
            }
            _ => {}
        }
        if random_id.is_some_and(|id| {
            self.requests
                .iter()
                .any(|request| request.random_id == Some(id))
        }) {
            return Err(RequestError::DuplicateRandomId);
        }
        let record = RequestRecord {
            request_id,
            session_id,
            kind,
            random_id,
            status: RequestStatus::Queued,
            msg_id: None,
            seqno: None,
            attempts: 0,
            reconciliation: None,
        };
        self.requests
            .try_reserve(1)
            .map_err(|_| RequestError::AllocationFailed)?;
        self.requests.push(record);
        Ok(())
    }

    /// Generates and stores a non-idempotent random_id with the injected
    /// CSPRNG before returning. No request is sent by this method.
    pub fn enqueue_non_idempotent_with_random<R: RandomSource + ?Sized>(
        &mut self,
        request_id: u64,
        session_id: i64,
        operation: WriteOperation,
        random: &mut R,
    ) -> Result<(), RequestError> {
        self.validate_new_request(request_id, session_id)?;
        let mut bytes = [0_u8; 8];
        random.fill_bytes(&mut bytes)?;
        self.enqueue(
            request_id,
            session_id,
            RequestKind::NonIdempotent(operation),
            Some(i64::from_le_bytes(bytes)),
        )
    }

    fn index(&self, request_id: u64) -> Result<usize, RequestError> {
        self.requests
            .iter()
            .position(|request| request.request_id == request_id)
            .ok_or(RequestError::UnknownRequest)
    }

    fn clear_retry_authorization(&mut self, request_id: u64) {
        if self.retry_authorization == Some(request_id) {
            self.retry_authorization = None;
        }
    }

    fn validate_random_id(
        request: &RequestRecord,
        supplied: Option<i64>,
    ) -> Result<(), RequestError> {
        match request.kind {
            RequestKind::Idempotent => {
                if request.random_id.is_some() || supplied.is_some() {
                    Err(RequestError::InvalidConfiguration)
                } else {
                    Ok(())
                }
            }
            RequestKind::NonIdempotent(_) => {
                let expected = request
                    .random_id
                    .ok_or(RequestError::InvalidConfiguration)?;
                if supplied == Some(expected) {
                    Ok(())
                } else {
                    Err(RequestError::RandomIdMismatch)
                }
            }
        }
    }

    /// Records a send already performed by the caller. The caller must supply
    /// the same retained random_id for non-idempotent writes (and `None` for
    /// idempotent requests). Initial sends transition `Queued -> Sent`; retries
    /// require the single-use authorization returned by `authorize_retry` and
    /// a strictly newer client msg_id in this session. seq_no allocation remains
    /// the session owner's responsibility.
    pub fn mark_sent(
        &mut self,
        request_id: u64,
        session_id: i64,
        msg_id: i64,
        seqno: i32,
        random_id: Option<i64>,
    ) -> Result<(), RequestError> {
        if session_id == 0 {
            return Err(RequestError::InvalidSession);
        }
        if session_id != self.session_id {
            return Err(RequestError::SessionMismatch);
        }
        if msg_id <= 0 || msg_id & 3 != 0 || msg_id as u32 == 0 {
            return Err(RequestError::InvalidMessageId);
        }
        if seqno < 0 {
            return Err(RequestError::InvalidSeqNo);
        }
        let index = self.index(request_id)?;
        let (status, previous_msg_id, attempts, kind, reconciliation) = {
            let request = &self.requests[index];
            (
                request.status,
                request.msg_id,
                request.attempts,
                request.kind,
                request.reconciliation,
            )
        };
        if !matches!(
            status,
            RequestStatus::Queued | RequestStatus::Sent | RequestStatus::Acked
        ) {
            return Err(RequestError::InvalidStatusTransition);
        }
        if attempts >= self.max_attempts {
            return Err(RequestError::RetryLimitExceeded);
        }
        Self::validate_random_id(&self.requests[index], random_id)?;
        match status {
            RequestStatus::Queued => {
                if previous_msg_id.is_some() || attempts != 0 {
                    return Err(RequestError::InvalidStatusTransition);
                }
                let request = &mut self.requests[index];
                request.msg_id = Some(msg_id);
                request.seqno = Some(seqno);
                request.attempts = 1;
                request.status = RequestStatus::Sent;
                request.reconciliation = None;
                Ok(())
            }
            RequestStatus::Sent | RequestStatus::Acked => {
                if self.retry_authorization != Some(request_id) {
                    return Err(RequestError::RetryNotAuthorized);
                }
                if kind.requires_random_id() {
                    match reconciliation {
                        Some(RandomIdReconciliation::NotFound) => {}
                        Some(RandomIdReconciliation::Found) => {
                            return Err(RequestError::RandomIdAlreadyPresent);
                        }
                        None => return Err(RequestError::ReconciliationRequired),
                    }
                }
                let previous = previous_msg_id.ok_or(RequestError::InvalidStatusTransition)?;
                if msg_id <= previous {
                    return Err(RequestError::InvalidMessageId);
                }
                {
                    let request = &mut self.requests[index];
                    request.msg_id = Some(msg_id);
                    request.seqno = Some(seqno);
                    request.attempts = attempts
                        .checked_add(1)
                        .ok_or(RequestError::RetryLimitExceeded)?;
                    request.status = RequestStatus::Sent;
                    // A previous NotFound result applies only to the prior attempt.
                    // The next retry needs a fresh random_id lookup.
                    request.reconciliation = None;
                }
                self.retry_authorization = None;
                Ok(())
            }
            _ => Err(RequestError::InvalidStatusTransition),
        }
    }

    /// Authorizes one retry or asks for random_id reconciliation. This method
    /// does not change the request status or perform a send. A second request
    /// cannot hold an authorization while another request's authorization is
    /// pending. Sent and ACKed requests may be retried; a retry returns the
    /// request to Sent while the new attempt awaits its ACK.
    pub fn authorize_retry(&mut self, request_id: u64) -> Result<RetryDecision, RequestError> {
        let index = self.index(request_id)?;
        let (status, attempts, kind, reconciliation) = {
            let request = &self.requests[index];
            (
                request.status,
                request.attempts,
                request.kind,
                request.reconciliation,
            )
        };
        if !matches!(status, RequestStatus::Sent | RequestStatus::Acked) {
            return Err(RequestError::InvalidStatusTransition);
        }
        if attempts >= self.max_attempts {
            return Err(RequestError::RetryLimitExceeded);
        }
        if kind.requires_random_id() {
            match reconciliation {
                Some(RandomIdReconciliation::Found) => {
                    return Err(RequestError::RandomIdAlreadyPresent);
                }
                Some(RandomIdReconciliation::NotFound) => {}
                None => return Ok(RetryDecision::ReconcileRandomId),
            }
        }
        if self.retry_authorization == Some(request_id) {
            return Ok(RetryDecision::Resend);
        }
        if self.retry_authorization.is_some() {
            return Err(RequestError::RetryNotAuthorized);
        }
        self.retry_authorization = Some(request_id);
        Ok(RetryDecision::Resend)
    }

    /// Records the caller's explicit server-side random_id reconciliation for
    /// a non-idempotent request. `observed_random_id` must equal the retained
    /// value. `Found` forbids blind retransmission; `NotFound` permits a later
    /// explicitly authorized retry with the same random_id. This is a trusted
    /// caller assertion after a lookup, not proof that a network lookup occurred.
    /// A NotFound outcome may be tightened to Found, which invalidates any pending
    /// retry authorization; Found can never be reversed to NotFound. Each new send
    /// attempt starts with a fresh reconciliation requirement.
    pub fn confirm_random_id_reconciliation(
        &mut self,
        request_id: u64,
        observed_random_id: i64,
        reconciliation: RandomIdReconciliation,
    ) -> Result<(), RequestError> {
        let index = self.index(request_id)?;
        let (kind, expected, status, existing) = {
            let request = &self.requests[index];
            (
                request.kind,
                request.random_id,
                request.status,
                request.reconciliation,
            )
        };
        if !kind.requires_random_id() {
            return Err(RequestError::InvalidConfiguration);
        }
        let expected = expected.ok_or(RequestError::InvalidConfiguration)?;
        if !matches!(status, RequestStatus::Sent | RequestStatus::Acked) {
            return Err(RequestError::InvalidStatusTransition);
        }
        if observed_random_id != expected {
            return Err(RequestError::RandomIdMismatch);
        }
        if let Some(previous) = existing {
            if previous == reconciliation {
                return Ok(());
            }
            if previous == RandomIdReconciliation::Found {
                return Err(RequestError::ReconciliationConflict);
            }
            // New evidence may tighten NotFound to Found, but may never weaken
            // Found back to NotFound. In either case a pending authorization must
            // not survive a changed reconciliation decision.
        }
        {
            self.requests[index].reconciliation = Some(reconciliation);
        }
        self.clear_retry_authorization(request_id);
        Ok(())
    }

    fn transition(
        &mut self,
        request_id: u64,
        allowed: &[RequestStatus],
        next: RequestStatus,
    ) -> Result<(), RequestError> {
        let index = self.index(request_id)?;
        if !allowed.contains(&self.requests[index].status) {
            return Err(RequestError::InvalidStatusTransition);
        }
        {
            self.requests[index].status = next;
        }
        self.clear_retry_authorization(request_id);
        Ok(())
    }

    pub fn mark_acked(&mut self, request_id: u64) -> Result<(), RequestError> {
        self.transition(request_id, &[RequestStatus::Sent], RequestStatus::Acked)
    }

    pub fn mark_answered(&mut self, request_id: u64) -> Result<(), RequestError> {
        self.transition(
            request_id,
            &[RequestStatus::Sent, RequestStatus::Acked],
            RequestStatus::Answered,
        )
    }

    pub fn mark_cancelled(&mut self, request_id: u64) -> Result<(), RequestError> {
        self.transition(
            request_id,
            &[
                RequestStatus::Queued,
                RequestStatus::Sent,
                RequestStatus::Acked,
            ],
            RequestStatus::Cancelled,
        )
    }

    pub fn mark_failed(&mut self, request_id: u64) -> Result<(), RequestError> {
        self.transition(
            request_id,
            &[
                RequestStatus::Queued,
                RequestStatus::Sent,
                RequestStatus::Acked,
            ],
            RequestStatus::Failed,
        )
    }

    /// Explicitly releases a terminal record so a long-lived tracker can make
    /// room for new work. Queued, Sent, and Acked records cannot be purged.
    /// This does not resend, reuse a random_id, or authorize a new request; the
    /// caller remains responsible for request/random ID uniqueness after purge.
    pub fn purge_terminal(&mut self, request_id: u64) -> Result<(), RequestError> {
        let index = self.index(request_id)?;
        if !matches!(
            self.requests[index].status,
            RequestStatus::Answered | RequestStatus::Cancelled | RequestStatus::Failed
        ) {
            return Err(RequestError::InvalidStatusTransition);
        }
        self.requests.remove(index);
        self.clear_retry_authorization(request_id);
        Ok(())
    }
}

impl fmt::Debug for RequestTracker {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("RequestTracker")
            .field("session_id", &self.session_id)
            .field("max_attempts", &self.max_attempts)
            .field("requests", &self.requests.len())
            .field("retry_authorization", &self.retry_authorization)
            .finish()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct TestRandom {
        bytes: [u8; 8],
        fail: bool,
    }

    impl TestRandom {
        fn new(bytes: [u8; 8]) -> Self {
            Self { bytes, fail: false }
        }

        fn failing() -> Self {
            Self {
                bytes: [0; 8],
                fail: true,
            }
        }
    }

    impl RandomSource for TestRandom {
        fn fill_bytes(&mut self, output: &mut [u8]) -> Result<(), RandomSourceError> {
            if self.fail || output.len() != self.bytes.len() {
                return Err(RandomSourceError);
            }
            output.copy_from_slice(&self.bytes);
            Ok(())
        }
    }

    #[test]
    fn idempotent_retry_requires_fresh_id_and_bounded_attempts() -> Result<(), RequestError> {
        let mut tracker = RequestTracker::new(42, 2)?;
        tracker.enqueue(7, 42, RequestKind::Idempotent, None)?;
        assert_eq!(
            tracker.get(7).map(RequestRecord::status),
            Some(RequestStatus::Queued)
        );
        assert_eq!(tracker.pending_requests().count(), 1);
        tracker.mark_sent(7, 42, 100, 1, None)?;
        assert_eq!(tracker.authorize_retry(7)?, RetryDecision::Resend);
        assert_eq!(
            tracker.mark_sent(7, 42, 100, 1, None),
            Err(RequestError::InvalidMessageId)
        );
        tracker.mark_sent(7, 42, 104, 3, None)?;
        assert_eq!(tracker.get(7).map(RequestRecord::attempts), Some(2));
        assert_eq!(
            tracker.authorize_retry(7),
            Err(RequestError::RetryLimitExceeded)
        );
        tracker.mark_acked(7)?;
        tracker.mark_answered(7)?;
        assert_eq!(
            tracker.get(7).map(RequestRecord::status),
            Some(RequestStatus::Answered)
        );
        assert_eq!(tracker.pending_len(), 0);
        assert_eq!(tracker.pending_requests().count(), 0);
        Ok(())
    }

    #[test]
    fn non_idempotent_retry_reuses_random_id_after_reconciliation() -> Result<(), RequestError> {
        let mut tracker = RequestTracker::new(42, 3)?;
        let mut random = TestRandom::new([0x11; 8]);
        tracker.enqueue_non_idempotent_with_random(
            9,
            42,
            WriteOperation::SendMessage,
            &mut random,
        )?;
        let random_id = tracker
            .get(9)
            .and_then(RequestRecord::random_id)
            .expect("non-idempotent request must have a random_id");
        assert_eq!(random_id, i64::from_le_bytes([0x11; 8]));
        tracker.mark_sent(9, 42, 100, 1, Some(random_id))?;
        assert_eq!(
            tracker.authorize_retry(9)?,
            RetryDecision::ReconcileRandomId
        );
        assert_eq!(
            tracker.mark_sent(9, 42, 104, 3, Some(random_id)),
            Err(RequestError::RetryNotAuthorized)
        );
        tracker.confirm_random_id_reconciliation(9, random_id, RandomIdReconciliation::NotFound)?;
        assert_eq!(tracker.authorize_retry(9)?, RetryDecision::Resend);
        tracker.mark_sent(9, 42, 104, 3, Some(random_id))?;
        assert_eq!(
            tracker.get(9).and_then(RequestRecord::random_id),
            Some(random_id)
        );
        assert_eq!(tracker.get(9).map(RequestRecord::attempts), Some(2));
        assert_eq!(tracker.get(9).and_then(RequestRecord::reconciliation), None);
        assert_eq!(
            tracker.authorize_retry(9)?,
            RetryDecision::ReconcileRandomId
        );
        tracker.confirm_random_id_reconciliation(9, random_id, RandomIdReconciliation::NotFound)?;
        assert_eq!(tracker.authorize_retry(9)?, RetryDecision::Resend);
        tracker.mark_sent(9, 42, 108, 5, Some(random_id))?;
        assert_eq!(tracker.get(9).map(RequestRecord::attempts), Some(3));
        assert_eq!(
            tracker.authorize_retry(9),
            Err(RequestError::RetryLimitExceeded)
        );
        Ok(())
    }

    #[test]
    fn found_random_id_forbids_blind_retransmission() -> Result<(), RequestError> {
        let mut tracker = RequestTracker::new(42, 2)?;
        tracker.enqueue(
            10,
            42,
            RequestKind::NonIdempotent(WriteOperation::SendMedia),
            Some(77),
        )?;
        tracker.mark_sent(10, 42, 100, 1, Some(77))?;
        assert_eq!(
            tracker.confirm_random_id_reconciliation(10, 78, RandomIdReconciliation::NotFound,),
            Err(RequestError::RandomIdMismatch)
        );
        tracker.confirm_random_id_reconciliation(10, 77, RandomIdReconciliation::NotFound)?;
        assert_eq!(tracker.authorize_retry(10)?, RetryDecision::Resend);
        tracker.confirm_random_id_reconciliation(10, 77, RandomIdReconciliation::Found)?;
        assert_eq!(
            tracker.authorize_retry(10),
            Err(RequestError::RandomIdAlreadyPresent)
        );
        assert_eq!(
            tracker.mark_sent(10, 42, 104, 3, Some(77)),
            Err(RequestError::RetryNotAuthorized)
        );
        assert_eq!(
            tracker.confirm_random_id_reconciliation(10, 77, RandomIdReconciliation::NotFound,),
            Err(RequestError::ReconciliationConflict)
        );
        tracker.mark_answered(10)?;
        Ok(())
    }

    #[test]
    fn acked_idempotent_request_can_be_retried_with_fresh_id() -> Result<(), RequestError> {
        let mut tracker = RequestTracker::new(42, 2)?;
        tracker.enqueue(11, 42, RequestKind::Idempotent, None)?;
        tracker.mark_sent(11, 42, 100, 1, None)?;
        tracker.mark_acked(11)?;
        assert_eq!(tracker.authorize_retry(11)?, RetryDecision::Resend);
        tracker.mark_sent(11, 42, 104, 3, None)?;
        assert_eq!(
            tracker.get(11).map(RequestRecord::status),
            Some(RequestStatus::Sent)
        );
        tracker.mark_acked(11)?;
        tracker.mark_answered(11)?;
        Ok(())
    }

    #[test]
    fn invalid_requests_and_terminal_transitions_fail_closed() -> Result<(), RequestError> {
        let mut tracker = RequestTracker::new(42, 2)?;
        tracker.enqueue(
            1,
            42,
            RequestKind::NonIdempotent(WriteOperation::SendMessage),
            Some(10),
        )?;
        assert_eq!(
            tracker.enqueue(1, 42, RequestKind::Idempotent, None),
            Err(RequestError::DuplicateRequest)
        );
        assert_eq!(
            tracker.enqueue(
                2,
                42,
                RequestKind::NonIdempotent(WriteOperation::ForwardMessages),
                Some(10),
            ),
            Err(RequestError::DuplicateRandomId)
        );
        assert_eq!(
            tracker.enqueue(2, 42, RequestKind::Idempotent, Some(11)),
            Err(RequestError::InvalidConfiguration)
        );
        assert_eq!(
            tracker.enqueue(
                2,
                42,
                RequestKind::NonIdempotent(WriteOperation::ForwardMessages),
                None,
            ),
            Err(RequestError::InvalidConfiguration)
        );
        assert_eq!(
            tracker.enqueue(2, 41, RequestKind::Idempotent, None),
            Err(RequestError::SessionMismatch)
        );
        assert_eq!(
            tracker.enqueue(0, 42, RequestKind::Idempotent, None),
            Err(RequestError::InvalidRequestId)
        );
        assert_eq!(
            tracker.mark_sent(1, 42, 100, 1, Some(11)),
            Err(RequestError::RandomIdMismatch)
        );
        assert_eq!(
            tracker.mark_sent(1, 42, 101, 1, Some(10)),
            Err(RequestError::InvalidMessageId)
        );
        assert_eq!(
            tracker.mark_sent(1, 42, 100, -1, Some(10)),
            Err(RequestError::InvalidSeqNo)
        );
        assert_eq!(
            tracker.mark_answered(1),
            Err(RequestError::InvalidStatusTransition)
        );
        assert_eq!(
            tracker.purge_terminal(1),
            Err(RequestError::InvalidStatusTransition)
        );
        tracker.mark_sent(1, 42, 100, 1, Some(10))?;
        tracker.confirm_random_id_reconciliation(1, 10, RandomIdReconciliation::NotFound)?;
        assert_eq!(tracker.authorize_retry(1)?, RetryDecision::Resend);
        tracker.mark_cancelled(1)?;
        assert_eq!(
            tracker.authorize_retry(1),
            Err(RequestError::InvalidStatusTransition)
        );
        assert_eq!(
            tracker.mark_sent(1, 42, 104, 3, Some(10)),
            Err(RequestError::InvalidStatusTransition)
        );
        Ok(())
    }

    #[test]
    fn every_known_write_requires_random_id() -> Result<(), RequestError> {
        for (index, operation) in [
            WriteOperation::SendMessage,
            WriteOperation::SendMedia,
            WriteOperation::ForwardMessages,
        ]
        .into_iter()
        .enumerate()
        {
            let mut tracker = RequestTracker::new(1, 1)?;
            let request_id = index as u64 + 1;
            assert_eq!(
                tracker.enqueue(request_id, 1, RequestKind::NonIdempotent(operation), None,),
                Err(RequestError::InvalidConfiguration)
            );
            tracker.enqueue(
                request_id,
                1,
                RequestKind::NonIdempotent(operation),
                Some(100 + request_id as i64),
            )?;
            assert!(
                tracker
                    .get(request_id)
                    .is_some_and(|record| record.kind().requires_random_id())
            );
        }
        Ok(())
    }

    #[test]
    fn random_source_failure_does_not_enqueue() -> Result<(), RequestError> {
        let mut tracker = RequestTracker::new(42, 1)?;
        let mut random = TestRandom::failing();
        assert_eq!(
            tracker.enqueue_non_idempotent_with_random(
                9,
                42,
                WriteOperation::SendMessage,
                &mut random,
            ),
            Err(RequestError::RandomSourceFailed)
        );
        assert!(tracker.is_empty());
        Ok(())
    }

    #[test]
    fn tracker_capacity_is_bounded() -> Result<(), RequestError> {
        let mut tracker = RequestTracker::new(1, 1)?;
        for request_id in 1..=MAX_TRACKED_REQUESTS as u64 {
            tracker.enqueue(request_id, 1, RequestKind::Idempotent, None)?;
        }
        assert_eq!(
            tracker.enqueue(
                MAX_TRACKED_REQUESTS as u64 + 1,
                1,
                RequestKind::Idempotent,
                None
            ),
            Err(RequestError::TooManyRequests)
        );
        assert_eq!(tracker.len(), MAX_TRACKED_REQUESTS);
        tracker.mark_cancelled(1)?;
        tracker.purge_terminal(1)?;
        assert_eq!(tracker.len(), MAX_TRACKED_REQUESTS - 1);
        tracker.enqueue(
            MAX_TRACKED_REQUESTS as u64 + 1,
            1,
            RequestKind::Idempotent,
            None,
        )?;
        assert_eq!(
            tracker.enqueue(
                MAX_TRACKED_REQUESTS as u64 + 2,
                1,
                RequestKind::Idempotent,
                None
            ),
            Err(RequestError::TooManyRequests)
        );
        Ok(())
    }
}
