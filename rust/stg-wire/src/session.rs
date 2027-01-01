#![forbid(unsafe_code)]

//! Sans-I/O session state shared by the MTProto primitives.
//!
//! `SessionOwner` composes the existing client/server message-ID allocators,
//! `ServerTime`, outgoing sequence numbers, replay tracking, and ACK batching.
//! It does not own a socket, an authorization key, a `SessionStore`, a login
//! flow, or a retransmission queue. Callers inject every clock and jitter value
//! and remain responsible for encrypting/decrypting records and sending batches.
//!
//! A received `DecryptedRecord` must already have come from the verified record
//! decryption path. The owner checks its metadata before observing the server
//! clock, then follows the reference order: observe time, check the synchronized
//! window, observe replay, and queue the constructor-appropriate ACK. The first
//! verified record can therefore bootstrap an otherwise uninitialized clock;
//! this is not an authentication or bootstrap from an arbitrary network packet.
//! Ordinary body constructors are not dispatched by this module. Service receive
//! methods validate the constructor's ACK policy and complete service-body shape
//! before committing clock, replay, or ACK changes. `receive_rpc_response` is an
//! explicit bounded composition for a direct `rpc_result`: it runs receive and
//! response decoding on private snapshots and commits both only on success.
//! Recursive wrapper/application dispatch remains a separate caller gate.

use core::fmt;

use crate::message_id::{MessageIdError, MessageType, ServerMessageIdAllocator, ServerTime};
use crate::mtproto::{MtprotoError, RPC_RESULT_CONSTRUCTOR_ID, ReplayDecision, ReplayTracker};
use crate::record::{
    DecryptedRecord, RecordError, validate_received_record_at_nanos,
    validate_received_record_metadata,
};
use crate::request::RequestTracker;
use crate::response::{ResponseError, ResponseRegistry, RpcResponse};
use crate::service::{
    AckBatch, AckBatchUpdate, AckBatcher, BadMessageAction, BadMsgNotification,
    DEFAULT_ACK_BATCH_SIZE, DEFAULT_ACK_FLUSH_MS, MessageIdAllocator, OutgoingSeqNo, ServiceError,
    plan_bad_message, validate_incoming_seq_no,
};
use crate::service_body::validate_service_body;

const NANOS_PER_MILLISECOND: i64 = 1_000_000;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SessionError {
    Record(RecordError),
    Service(ServiceError),
    Clock(MessageIdError),
    InvalidConfiguration,
    PendingRequestsUnresolved,
}

impl fmt::Display for SessionError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Record(error) => write!(f, "session record error: {error}"),
            Self::Service(error) => write!(f, "session service error: {error}"),
            Self::Clock(error) => write!(f, "session clock error: {error}"),
            Self::InvalidConfiguration => f.write_str("invalid session owner configuration"),
            Self::PendingRequestsUnresolved => {
                f.write_str("pending requests must be reconciled before replacing the session")
            }
        }
    }
}

impl From<RecordError> for SessionError {
    fn from(error: RecordError) -> Self {
        Self::Record(error)
    }
}

impl From<ServiceError> for SessionError {
    fn from(error: ServiceError) -> Self {
        Self::Service(error)
    }
}

impl From<MessageIdError> for SessionError {
    fn from(error: MessageIdError) -> Self {
        Self::Clock(error)
    }
}

impl From<MtprotoError> for SessionError {
    fn from(error: MtprotoError) -> Self {
        Self::Record(RecordError::from(error))
    }
}

/// Error from the atomic session + RPC response composition.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SessionResponseError {
    Session(SessionError),
    Response(ResponseError),
    SessionMismatch,
}

impl fmt::Display for SessionResponseError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Session(error) => write!(formatter, "session response error: {error}"),
            Self::Response(error) => write!(formatter, "RPC response error: {error}"),
            Self::SessionMismatch => {
                formatter.write_str("session owner, registry, and tracker sessions differ")
            }
        }
    }
}

impl From<SessionError> for SessionResponseError {
    fn from(error: SessionError) -> Self {
        Self::Session(error)
    }
}

impl From<ResponseError> for SessionResponseError {
    fn from(error: ResponseError) -> Self {
        Self::Response(error)
    }
}

/// Header values allocated for one outgoing client record.
///
/// The body, salt, encrypted envelope, and transport remain caller-owned.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct OutgoingHeaders {
    pub session_id: i64,
    pub msg_id: i64,
    pub seqno: i32,
}

/// The receive-side decisions returned after all owner state updates succeed.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SessionReceive {
    pub replay: ReplayDecision,
    /// Final ACK decision, including service-constructor exceptions.
    pub acknowledge: bool,
    pub ack_update: AckBatchUpdate,
    pub server_time_changed: bool,
}

#[derive(Clone, Copy)]
enum ClientAllocation {
    ApiRpc,
    Constructor(u32),
    ExplicitConstructor(u32, bool),
}

/// State belonging to one MTProto session.
///
/// The type is intentionally a single-session owner. Starting a genuinely new
/// session requires caller reconciliation and an explicit replacement through
/// `replace_with_new_session`; counters and pending state are never reset
/// implicitly. Client allocation
/// uses the synchronized server clock, matching the pinned gotd default ID
/// source. The server allocator is exposed for deterministic mock-server tests
/// and must not be used to emit server IDs from a real client.
pub struct SessionOwner {
    session_id: i64,
    client_msg_ids: MessageIdAllocator,
    server_msg_ids: ServerMessageIdAllocator,
    outgoing_seqno: OutgoingSeqNo,
    server_time: ServerTime,
    replay: ReplayTracker,
    acks: AckBatcher,
    ack_batch_size: usize,
    ack_flush_interval_ms: i64,
}

impl SessionOwner {
    /// Private snapshot used only to make receive + RPC response commit
    /// atomic. Keeping this off the public Clone API preserves session gates.
    fn clone_for_rpc_response(&self) -> Self {
        Self {
            session_id: self.session_id,
            client_msg_ids: self.client_msg_ids.clone(),
            server_msg_ids: self.server_msg_ids.clone(),
            outgoing_seqno: self.outgoing_seqno.clone(),
            server_time: self.server_time.clone(),
            replay: self.replay.clone(),
            acks: self.acks.clone(),
            ack_batch_size: self.ack_batch_size,
            ack_flush_interval_ms: self.ack_flush_interval_ms,
        }
    }

    pub fn new(
        session_id: i64,
        server_time: ServerTime,
        ack_now_unix_ms: i64,
    ) -> Result<Self, SessionError> {
        Self::with_ack_config(
            session_id,
            server_time,
            ack_now_unix_ms,
            DEFAULT_ACK_BATCH_SIZE,
            DEFAULT_ACK_FLUSH_MS,
        )
    }

    pub fn with_ack_config(
        session_id: i64,
        server_time: ServerTime,
        ack_now_unix_ms: i64,
        batch_size: usize,
        flush_interval_ms: i64,
    ) -> Result<Self, SessionError> {
        if ack_now_unix_ms < 0 {
            return Err(SessionError::InvalidConfiguration);
        }
        let acks =
            AckBatcher::with_config(session_id, ack_now_unix_ms, batch_size, flush_interval_ms)?;
        let replay = ReplayTracker::new()?;
        Ok(Self {
            session_id,
            client_msg_ids: MessageIdAllocator::new(),
            server_msg_ids: ServerMessageIdAllocator::new(),
            outgoing_seqno: OutgoingSeqNo::new(),
            server_time,
            replay,
            acks,
            ack_batch_size: batch_size,
            ack_flush_interval_ms: flush_interval_ms,
        })
    }

    /// Replaces this owner at an explicit new-session boundary.
    ///
    /// The caller must first reconcile every pending request and replace the
    /// connection as required by the bad-message policy. This method performs
    /// no I/O and does not automatically resend anything. A nonzero, different
    /// session ID is required so this cannot be used to bypass monotonic state
    /// by resetting the same session. The replacement is constructed before it
    /// is assigned; on every error the old owner and its state remain intact.
    /// ACK count/time configuration is preserved for the new session.
    pub fn replace_with_new_session(
        &mut self,
        new_session_id: i64,
        server_time: ServerTime,
        ack_now_unix_ms: i64,
        pending_requests_reconciled: bool,
    ) -> Result<(), SessionError> {
        if !pending_requests_reconciled {
            return Err(SessionError::PendingRequestsUnresolved);
        }
        if new_session_id == 0 || new_session_id == self.session_id {
            return Err(SessionError::InvalidConfiguration);
        }
        let replacement = Self::with_ack_config(
            new_session_id,
            server_time,
            ack_now_unix_ms,
            self.ack_batch_size,
            self.ack_flush_interval_ms,
        )?;
        *self = replacement;
        Ok(())
    }

    /// Applies the code-17 recovery boundary without performing I/O.
    ///
    /// The notification's own server `msg_id`, not `bad_msg_id`, is used to
    /// correct the clock on a clone. The corrected clock is installed only when
    /// the explicit new-session replacement also succeeds. Other bad-message
    /// codes, invalid notification IDs, and failed reconciliation leave this
    /// owner unchanged. Pending requests still require caller reconciliation;
    /// no connection replacement or resend is performed here.
    pub fn replace_with_new_session_after_bad_message(
        &mut self,
        notification: &BadMsgNotification,
        notification_msg_id: i64,
        new_session_id: i64,
        local_now_unix_nanos: i64,
        pending_requests_reconciled: bool,
    ) -> Result<(), SessionError> {
        if plan_bad_message(notification)? != BadMessageAction::SynchronizeTimeAndNewSession {
            return Err(SessionError::InvalidConfiguration);
        }
        let ack_now_unix_ms = local_now_ms(local_now_unix_nanos)?;
        let mut server_time = self.server_time.clone();
        server_time.reset_message(notification_msg_id, local_now_unix_nanos)?;
        self.replace_with_new_session(
            new_session_id,
            server_time,
            ack_now_unix_ms,
            pending_requests_reconciled,
        )
    }

    pub const fn session_id(&self) -> i64 {
        self.session_id
    }

    pub const fn client_msg_id_last(&self) -> i64 {
        self.client_msg_ids.last()
    }

    pub const fn server_msg_id_last(&self) -> i64 {
        self.server_msg_ids.last()
    }

    pub const fn content_message_count(&self) -> u32 {
        self.outgoing_seqno.content_message_count()
    }

    pub const fn server_time(&self) -> &ServerTime {
        &self.server_time
    }

    pub fn replay_len(&self) -> usize {
        self.replay.len()
    }

    pub fn pending_ack_len(&self) -> usize {
        self.acks.pending_len()
    }

    /// Allocates an API RPC header with the mandatory content-related seq_no.
    /// Both counters are committed only after both allocations succeed.
    pub fn allocate_api_rpc(
        &mut self,
        local_now_unix_nanos: i64,
        jitter: u32,
    ) -> Result<OutgoingHeaders, SessionError> {
        self.allocate_client(local_now_unix_nanos, jitter, ClientAllocation::ApiRpc)
    }

    /// Allocates a constructor header using its verified automatic seq_no
    /// policy. `Either` and `Unverified` constructors fail closed here.
    pub fn allocate_constructor(
        &mut self,
        constructor_id: u32,
        local_now_unix_nanos: i64,
        jitter: u32,
    ) -> Result<OutgoingHeaders, SessionError> {
        self.allocate_client(
            local_now_unix_nanos,
            jitter,
            ClientAllocation::Constructor(constructor_id),
        )
    }

    /// Allocates after an explicit parity choice for an `Either` constructor.
    /// Mandatory policies still reject the wrong parity.
    pub fn allocate_constructor_explicit(
        &mut self,
        constructor_id: u32,
        local_now_unix_nanos: i64,
        jitter: u32,
        content_related: bool,
    ) -> Result<OutgoingHeaders, SessionError> {
        self.allocate_client(
            local_now_unix_nanos,
            jitter,
            ClientAllocation::ExplicitConstructor(constructor_id, content_related),
        )
    }

    fn allocate_client(
        &mut self,
        local_now_unix_nanos: i64,
        jitter: u32,
        allocation: ClientAllocation,
    ) -> Result<OutgoingHeaders, SessionError> {
        let server_now = self.server_time.server_now(local_now_unix_nanos)?;
        // Clone only the two small outgoing counters. If either operation
        // fails, the owner retains its previous msg_id and seq_no state.
        let mut msg_ids = self.client_msg_ids.clone();
        let msg_id = msg_ids.next(server_now, jitter)?;
        let mut seqno_state = self.outgoing_seqno.clone();
        let seqno = match allocation {
            ClientAllocation::ApiRpc => seqno_state.next_api_rpc()?,
            ClientAllocation::Constructor(constructor_id) => {
                seqno_state.next_for_constructor(constructor_id)?
            }
            ClientAllocation::ExplicitConstructor(constructor_id, content_related) => {
                seqno_state.next_explicit(constructor_id, content_related)?
            }
        };
        self.client_msg_ids = msg_ids;
        self.outgoing_seqno = seqno_state;
        Ok(OutgoingHeaders {
            session_id: self.session_id,
            msg_id,
            seqno,
        })
    }

    /// Allocates a server response/from-server ID for a deterministic mock
    /// server. Client allocation counters are not touched.
    pub fn allocate_server_message(
        &mut self,
        local_now_unix_nanos: i64,
        jitter: u32,
        kind: MessageType,
    ) -> Result<i64, SessionError> {
        if kind == MessageType::Client {
            return Err(MessageIdError::InvalidMessageType.into());
        }
        let server_now = self.server_time.server_now(local_now_unix_nanos)?;
        Ok(self.server_msg_ids.next(server_now, jitter, kind)?)
    }

    /// Validates and accounts for an ordinary top-level record. The caller
    /// remains responsible for constructor/body validation and dispatch.
    pub fn receive_record(
        &mut self,
        record: &DecryptedRecord,
        local_now_unix_nanos: i64,
    ) -> Result<SessionReceive, SessionError> {
        self.receive(record, local_now_unix_nanos, None)
    }

    /// Validates and accounts for a service record using its constructor's
    /// incoming ACK policy and bounded body codec. Unknown, unverified,
    /// mismatched, truncated, and trailing-body inputs fail before any owner
    /// state is committed. Nested application objects still require caller
    /// dispatch validation.
    pub fn receive_service_record(
        &mut self,
        record: &DecryptedRecord,
        constructor_id: u32,
        local_now_unix_nanos: i64,
    ) -> Result<SessionReceive, SessionError> {
        self.receive(record, local_now_unix_nanos, Some(constructor_id))
    }

    /// Atomically receives one direct `rpc_result` record and routes its
    /// response through the caller's registry and request tracker.
    ///
    /// The owner, registry, and tracker must belong to the same session. The
    /// receive and response decode run on clones; the original owner, replay
    /// window, ACK queue, registry, and tracker are committed only after both
    /// operations succeed. A malformed response therefore cannot consume a
    /// replay ID or partially mark a request answered.
    ///
    /// This bounded composition accepts a complete top-level `rpc_result` whose
    /// result is handled by `ResponseRegistry` directly. Containers, `msg_copy`,
    /// gzip, and other recursive wrapper dispatch remain a separate gate. The
    /// record must already have come from verified decryption; no socket or
    /// authentication operation is performed here.
    pub fn receive_rpc_response<'a>(
        &mut self,
        record: &'a DecryptedRecord,
        local_now_unix_nanos: i64,
        registry: &mut ResponseRegistry,
        tracker: &mut RequestTracker,
    ) -> Result<(SessionReceive, RpcResponse<'a>), SessionResponseError> {
        if self.session_id != registry.session_id() || self.session_id != tracker.session_id() {
            return Err(SessionResponseError::SessionMismatch);
        }
        let mut next_owner = self.clone_for_rpc_response();
        let mut next_registry = registry.clone_for_rpc_response();
        let mut next_tracker = tracker.clone_for_rpc_response();
        let receive = next_owner.receive_service_record(
            record,
            RPC_RESULT_CONSTRUCTOR_ID,
            local_now_unix_nanos,
        )?;
        let response = next_registry.decode(&mut next_tracker, &record.body)?;
        *self = next_owner;
        *registry = next_registry;
        *tracker = next_tracker;
        Ok((receive, response))
    }

    fn receive(
        &mut self,
        record: &DecryptedRecord,
        local_now_unix_nanos: i64,
        constructor_id: Option<u32>,
    ) -> Result<SessionReceive, SessionError> {
        // This check precedes every mutation, including the first clock
        // observation. The record itself must already be authenticated.
        validate_received_record_metadata(record, self.session_id)?;
        let service_ack = match constructor_id {
            Some(constructor_id) => Some(validate_incoming_seq_no(constructor_id, record.seqno)?),
            None => None,
        };
        if let Some(constructor_id) = constructor_id {
            validate_service_body(
                &record.body,
                constructor_id,
                record.msg_id,
                record.seqno,
                record.session_id,
            )?;
        }
        let ack_now_ms = local_now_ms(local_now_unix_nanos)?;

        // Follow the pinned receive order on clones: observe the server clock,
        // check the synchronized window and replay, then update ACK state. No
        // field is committed until every step succeeds, so a malformed body or
        // a late replay/ACK error cannot partially mutate the owner.
        let mut next_time = self.server_time.clone();
        let server_time_changed = next_time.observe_message(record.msg_id, local_now_unix_nanos)?;
        let server_now = next_time.server_now(local_now_unix_nanos)?;
        let mut next_replay = self.replay.clone();
        let outcome = validate_received_record_at_nanos(
            record,
            self.session_id,
            server_now,
            &mut next_replay,
        )?;
        let mut next_acks = self.acks.clone();
        let ack_update = match constructor_id {
            Some(constructor_id) => next_acks.push_service(
                self.session_id,
                record.msg_id,
                constructor_id,
                record.seqno,
                ack_now_ms,
            )?,
            None => next_acks.push(self.session_id, record.msg_id, record.seqno, ack_now_ms)?,
        };
        let acknowledge = service_ack.unwrap_or(outcome.acknowledge);
        self.server_time = next_time;
        self.replay = next_replay;
        self.acks = next_acks;
        Ok(SessionReceive {
            replay: outcome.replay,
            acknowledge,
            ack_update,
            server_time_changed,
        })
    }

    /// Flushes a due ACK batch using the injected local Unix clock.
    pub fn flush_due(
        &mut self,
        local_now_unix_nanos: i64,
    ) -> Result<Option<AckBatch>, SessionError> {
        Ok(self.acks.flush_due(local_now_ms(local_now_unix_nanos)?))
    }

    /// Takes the current batch for standalone `msgs_ack` or piggybacking.
    pub fn take_ack_batch(
        &mut self,
        local_now_unix_nanos: i64,
    ) -> Result<Option<AckBatch>, SessionError> {
        Ok(self.acks.take_batch(local_now_ms(local_now_unix_nanos)?))
    }
}

fn local_now_ms(local_now_unix_nanos: i64) -> Result<i64, SessionError> {
    if local_now_unix_nanos < 0 {
        return Err(MessageIdError::InvalidTime.into());
    }
    Ok(local_now_unix_nanos / NANOS_PER_MILLISECOND)
}

#[cfg(test)]
mod tests {
    use super::*;
    use alloc::vec;
    use alloc::vec::Vec;
    use stg_tl::{TlError, TlString, Writer};

    use crate::message_id::{NANOS_PER_SECOND, message_creation_nanos, message_type};
    use crate::mtproto::{MSGS_ACK_CONSTRUCTOR_ID, RpcResult, encode_rpc_result};
    use crate::request::{RequestKind, RequestStatus, RequestTracker};
    use crate::response::{ResponseDecoder, ResponseError, ResponseRegistry};
    use crate::rpc::{RpcError, encode_rpc_error};
    use crate::service::{
        MSG_RESEND_REQ_CONSTRUCTOR_ID, NEW_SESSION_CREATED_CONSTRUCTOR_ID, PING_CONSTRUCTOR_ID,
        RPC_ANSWER_UNKNOWN_CONSTRUCTOR_ID,
    };

    const LOCAL_NOW: i64 = 1_700_000_000_000_000_000;

    fn owner(server_time: ServerTime) -> Result<SessionOwner, SessionError> {
        SessionOwner::with_ack_config(42, server_time, 0, 2, 2_000)
    }

    fn record(session_id: i64, msg_id: i64, seqno: i32) -> DecryptedRecord {
        DecryptedRecord {
            salt: 1,
            session_id,
            msg_id,
            seqno,
            body: vec![0x11; 4],
            padding_len: 12,
        }
    }

    fn service_record(
        session_id: i64,
        msg_id: i64,
        seqno: i32,
        body: Vec<u8>,
    ) -> Result<DecryptedRecord, RecordError> {
        let padding_len = crate::record::padding_len_for(body.len(), 0)?;
        Ok(DecryptedRecord {
            salt: 1,
            session_id,
            msg_id,
            seqno,
            body,
            padding_len,
        })
    }

    fn service_body(constructor_id: u32, fields: &[u8]) -> Result<Vec<u8>, ServiceError> {
        let mut writer = Writer::new();
        writer.write_u32(constructor_id)?;
        writer.write_raw(fields)?;
        Ok(writer.into_inner())
    }

    fn rpc_error_body() -> Vec<u8> {
        let error = RpcError::new(429, TlString::from_text("FLOOD_WAIT_17"));
        encode_rpc_error(&error).expect("deterministic RPC error fixture")
    }

    fn rpc_result_body(request_msg_id: i64, result: &[u8]) -> Vec<u8> {
        encode_rpc_result(&RpcResult::new(request_msg_id, result))
            .expect("deterministic RPC result fixture")
    }

    fn rpc_tracker(request_id: u64, request_msg_id: i64) -> RequestTracker {
        let mut tracker = RequestTracker::new(42, 3).expect("deterministic request tracker");
        tracker
            .enqueue(request_id, 42, RequestKind::Idempotent, None)
            .expect("enqueue RPC fixture request");
        tracker
            .mark_sent(request_id, 42, request_msg_id, 1, None)
            .expect("mark RPC fixture request sent");
        tracker
    }

    fn id_at(nanos: i64, kind: MessageType) -> Result<i64, SessionError> {
        Ok(ServerMessageIdAllocator::new().next(nanos, 0, kind)?)
    }

    #[test]
    fn client_allocation_uses_server_time_and_commits_both_counters() -> Result<(), SessionError> {
        let local = 1_539_214_926_000_013_600;
        let mut owner = owner(ServerTime::with_seed(0))?;
        let first = owner.allocate_api_rpc(local, 0)?;
        assert_eq!(first.session_id, 42);
        assert_eq!(first.msg_id, 0x5bbe_8e4e_0000_e428);
        assert_eq!(first.seqno, 1);
        let second = owner.allocate_api_rpc(local, 0)?;
        assert!(second.msg_id > first.msg_id);
        assert_eq!(second.seqno, 3);

        let non_content = owner.allocate_constructor(MSGS_ACK_CONSTRUCTOR_ID, local, 0)?;
        assert_eq!(non_content.seqno, 4);
        assert_eq!(owner.content_message_count(), 2);
        let explicit =
            owner.allocate_constructor_explicit(MSG_RESEND_REQ_CONSTRUCTOR_ID, local, 0, true)?;
        assert_eq!(explicit.seqno, 5);
        assert_eq!(owner.content_message_count(), 3);

        let before = (owner.client_msg_id_last(), owner.content_message_count());
        assert_eq!(
            owner.allocate_constructor(0x1234_5678, local, 0),
            Err(SessionError::Service(ServiceError::UnsupportedConstructor(
                0x1234_5678
            )))
        );
        assert_eq!(
            owner.allocate_constructor(MSG_RESEND_REQ_CONSTRUCTOR_ID, local, 0),
            Err(SessionError::Service(ServiceError::AmbiguousSeqNoPolicy(
                MSG_RESEND_REQ_CONSTRUCTOR_ID
            )))
        );
        assert_eq!(
            owner.allocate_api_rpc(-1, 0),
            Err(SessionError::Clock(MessageIdError::InvalidTime))
        );
        assert_eq!(
            (owner.client_msg_id_last(), owner.content_message_count()),
            before
        );
        Ok(())
    }

    #[test]
    fn uninitialized_clock_fails_closed_without_allocating() -> Result<(), SessionError> {
        let mut owner = owner(ServerTime::new())?;
        assert_eq!(
            owner.allocate_api_rpc(LOCAL_NOW, 0),
            Err(SessionError::Clock(MessageIdError::TimeNotInitialized))
        );
        assert_eq!(owner.client_msg_id_last(), 0);
        assert_eq!(owner.content_message_count(), 0);
        Ok(())
    }

    #[test]
    fn mock_server_allocator_keeps_yield_and_client_state_separate() -> Result<(), SessionError> {
        let mut owner = owner(ServerTime::with_seed(0))?;
        let response = owner.allocate_server_message(LOCAL_NOW, 0, MessageType::ServerResponse)?;
        let from_server = owner.allocate_server_message(LOCAL_NOW, 0, MessageType::FromServer)?;
        assert_eq!(message_type(response)?, MessageType::ServerResponse);
        assert_eq!(message_type(from_server)?, MessageType::FromServer);
        assert!(response < from_server);
        assert_eq!(owner.client_msg_id_last(), 0);
        assert_eq!(owner.content_message_count(), 0);
        assert_eq!(
            owner.allocate_server_message(LOCAL_NOW, 0, MessageType::Client),
            Err(SessionError::Clock(MessageIdError::InvalidMessageType))
        );
        Ok(())
    }

    #[test]
    fn verified_record_bootstraps_replay_and_repairs_lost_ack() -> Result<(), SessionError> {
        let msg_id = id_at(LOCAL_NOW, MessageType::FromServer)?;
        let record = record(42, msg_id, 1);
        let mut owner = owner(ServerTime::new())?;
        let first = owner.receive_record(&record, LOCAL_NOW)?;
        assert_eq!(first.replay, ReplayDecision::Accepted);
        assert!(first.acknowledge);
        assert!(first.server_time_changed);
        assert!(first.ack_update.batch.is_none());
        assert_eq!(owner.replay_len(), 1);
        assert_eq!(owner.pending_ack_len(), 1);
        assert_eq!(owner.server_time().offset(), Some(0));

        let duplicate = owner.receive_record(&record, LOCAL_NOW)?;
        assert_eq!(duplicate.replay, ReplayDecision::Duplicate);
        assert!(duplicate.acknowledge);
        assert_eq!(owner.pending_ack_len(), 1);
        let batch = owner
            .take_ack_batch(LOCAL_NOW)?
            .expect("the pending ACK must be takeable");
        assert_eq!(batch.session_id, 42);
        assert_eq!(batch.msg_ids, vec![msg_id]);

        // A duplicate after the batch was sent queues a fresh ACK even though
        // its body must not be dispatched again.
        let repair = owner.receive_record(&record, LOCAL_NOW)?;
        assert_eq!(repair.replay, ReplayDecision::Duplicate);
        assert!(repair.acknowledge);
        assert_eq!(owner.pending_ack_len(), 1);
        assert_eq!(message_creation_nanos(msg_id)?, LOCAL_NOW);
        Ok(())
    }

    #[test]
    fn service_ack_exceptions_and_unknown_constructors_are_fail_closed() -> Result<(), SessionError>
    {
        let mut owner = owner(ServerTime::with_seed(0))?;
        let first_id = id_at(LOCAL_NOW, MessageType::FromServer)?;
        let mut created_fields = Vec::new();
        created_fields.extend_from_slice(&first_id.to_le_bytes());
        created_fields.extend_from_slice(&1_i64.to_le_bytes());
        created_fields.extend_from_slice(&2_i64.to_le_bytes());
        let created = service_record(
            42,
            first_id,
            2,
            service_body(NEW_SESSION_CREATED_CONSTRUCTOR_ID, &created_fields)?,
        )?;
        let created_result = owner.receive_service_record(
            &created,
            NEW_SESSION_CREATED_CONSTRUCTOR_ID,
            LOCAL_NOW,
        )?;
        assert!(created_result.acknowledge);
        assert_eq!(owner.pending_ack_len(), 1);
        let cleared = owner
            .take_ack_batch(LOCAL_NOW)?
            .expect("the service ACK must be takeable");
        assert_eq!(cleared.msg_ids, vec![first_id]);

        let ping_id =
            ServerMessageIdAllocator::new().next(LOCAL_NOW, 4, MessageType::FromServer)?;
        let ping = service_record(
            42,
            ping_id,
            1,
            service_body(PING_CONSTRUCTOR_ID, &7_i64.to_le_bytes())?,
        )?;
        let ping_result = owner.receive_service_record(&ping, PING_CONSTRUCTOR_ID, LOCAL_NOW)?;
        assert!(!ping_result.acknowledge);
        assert_eq!(owner.pending_ack_len(), 0);

        let before = (
            owner.replay_len(),
            owner.pending_ack_len(),
            owner.server_time().offset(),
        );
        let unknown_id =
            ServerMessageIdAllocator::new().next(LOCAL_NOW, 8, MessageType::FromServer)?;
        let unknown = record(42, unknown_id, 1);
        assert_eq!(
            owner.receive_service_record(&unknown, 0x1234_5678, LOCAL_NOW),
            Err(SessionError::Service(ServiceError::UnsupportedConstructor(
                0x1234_5678
            )))
        );
        assert_eq!(
            owner.receive_service_record(&unknown, RPC_ANSWER_UNKNOWN_CONSTRUCTOR_ID, LOCAL_NOW,),
            Err(SessionError::Service(ServiceError::UnverifiedConstructor(
                RPC_ANSWER_UNKNOWN_CONSTRUCTOR_ID
            )))
        );
        assert_eq!(
            (
                owner.replay_len(),
                owner.pending_ack_len(),
                owner.server_time().offset()
            ),
            before
        );

        let even_id =
            ServerMessageIdAllocator::new().next(LOCAL_NOW, 12, MessageType::FromServer)?;
        let even = record(42, even_id, 2);
        let even_result = owner.receive_record(&even, LOCAL_NOW)?;
        assert!(!even_result.acknowledge);
        assert_eq!(owner.pending_ack_len(), 0);
        Ok(())
    }

    #[test]
    fn malformed_service_body_does_not_commit_receive_state() -> Result<(), SessionError> {
        let msg_id = id_at(LOCAL_NOW, MessageType::FromServer)?;
        let mut owner = owner(ServerTime::new())?;
        let malformed = service_record(
            42,
            msg_id,
            2,
            service_body(NEW_SESSION_CREATED_CONSTRUCTOR_ID, &[])?,
        )?;
        assert!(matches!(
            owner.receive_service_record(&malformed, NEW_SESSION_CREATED_CONSTRUCTOR_ID, LOCAL_NOW),
            Err(SessionError::Service(_))
        ));
        assert_eq!(owner.replay_len(), 0);
        assert_eq!(owner.pending_ack_len(), 0);
        assert!(!owner.server_time().is_observed());

        // The failed attempt did not consume the replay ID or observe the
        // clock, so the same authenticated record can be retried with a valid
        // body and then commits normally.
        let mut fields = Vec::new();
        fields.extend_from_slice(&msg_id.to_le_bytes());
        fields.extend_from_slice(&1_i64.to_le_bytes());
        fields.extend_from_slice(&2_i64.to_le_bytes());
        let valid = service_record(
            42,
            msg_id,
            2,
            service_body(NEW_SESSION_CREATED_CONSTRUCTOR_ID, &fields)?,
        )?;
        let result =
            owner.receive_service_record(&valid, NEW_SESSION_CREATED_CONSTRUCTOR_ID, LOCAL_NOW)?;
        assert_eq!(result.replay, ReplayDecision::Accepted);
        assert_eq!(owner.replay_len(), 1);
        assert_eq!(owner.pending_ack_len(), 1);
        Ok(())
    }

    #[test]
    fn replay_failure_does_not_partially_commit_owner() -> Result<(), SessionError> {
        let seconds = LOCAL_NOW / NANOS_PER_SECOND;
        let high = (seconds as u64) << 32;
        let mut owner = owner(ServerTime::with_seed(0))?;
        // Keep 501 distinct IDs in the replay window. The oldest retained ID
        // is therefore above the ID used by the rejected record below.
        for index in 0..501_u64 {
            let msg_id = (high | (1_001 + index * 2)) as i64;
            owner.receive_record(&record(42, msg_id, 1), LOCAL_NOW)?;
        }
        let old = record(42, (high | 1) as i64, 1);
        let before = (
            owner.replay_len(),
            owner.pending_ack_len(),
            owner.server_time().offset(),
        );
        assert_eq!(
            owner.receive_record(&old, LOCAL_NOW),
            Err(SessionError::Record(RecordError::ReplayTooOld))
        );
        assert_eq!(
            (
                owner.replay_len(),
                owner.pending_ack_len(),
                owner.server_time().offset(),
            ),
            before
        );
        Ok(())
    }

    #[test]
    fn ack_count_and_local_time_thresholds_are_composed() -> Result<(), SessionError> {
        let first_id = id_at(LOCAL_NOW, MessageType::FromServer)?;
        let second_id =
            ServerMessageIdAllocator::new().next(LOCAL_NOW, 4, MessageType::FromServer)?;
        let mut count_owner = owner(ServerTime::with_seed(0))?;
        count_owner.receive_record(&record(42, first_id, 1), LOCAL_NOW)?;
        let second = count_owner.receive_record(&record(42, second_id, 1), LOCAL_NOW)?;
        let batch = second
            .ack_update
            .batch
            .expect("two IDs must reach the configured count threshold");
        assert_eq!(batch.msg_ids, vec![first_id, second_id]);
        assert_eq!(count_owner.pending_ack_len(), 0);

        let mut time_owner = owner(ServerTime::with_seed(0))?;
        time_owner.receive_record(&record(42, first_id, 1), LOCAL_NOW)?;
        assert!(time_owner.flush_due(LOCAL_NOW + 1_999_999_999)?.is_none());
        let due = time_owner
            .flush_due(LOCAL_NOW + 2_000_000_000)?
            .expect("the local flush interval must be due");
        assert_eq!(due.msg_ids, vec![first_id]);
        assert!(time_owner.flush_due(LOCAL_NOW + 4_000_000_000)?.is_none());
        Ok(())
    }

    #[test]
    fn invalid_metadata_does_not_bootstrap_or_observe_replay() -> Result<(), SessionError> {
        let msg_id = id_at(LOCAL_NOW, MessageType::FromServer)?;
        let mut owner = owner(ServerTime::with_seed(0))?;
        let wrong_session = record(41, msg_id, 1);
        assert_eq!(
            owner.receive_record(&wrong_session, LOCAL_NOW),
            Err(SessionError::Record(RecordError::InvalidSession))
        );
        let mut malformed = record(42, msg_id, 1);
        malformed.padding_len = 11;
        assert_eq!(
            owner.receive_record(&malformed, LOCAL_NOW),
            Err(SessionError::Record(RecordError::InvalidPadding))
        );
        assert_eq!(owner.replay_len(), 0);
        assert!(!owner.server_time().is_observed());
        Ok(())
    }

    #[test]
    fn old_record_is_rejected_without_replay_or_ack_mutation() -> Result<(), SessionError> {
        let first = record(42, id_at(LOCAL_NOW, MessageType::FromServer)?, 1);
        let mut owner = owner(ServerTime::with_seed(0))?;
        owner.receive_record(&first, LOCAL_NOW)?;
        let old = record(
            42,
            id_at(LOCAL_NOW - 301 * NANOS_PER_SECOND, MessageType::FromServer)?,
            1,
        );
        assert_eq!(
            owner.receive_record(&old, LOCAL_NOW),
            Err(SessionError::Record(RecordError::MessageOutsideTimeWindow))
        );
        assert_eq!(owner.replay_len(), 1);
        assert_eq!(owner.pending_ack_len(), 1);
        assert_eq!(owner.server_time().offset(), Some(0));
        Ok(())
    }

    #[test]
    fn reordered_unseen_id_is_accepted_once_without_global_monotonicity() -> Result<(), SessionError>
    {
        let first = id_at(LOCAL_NOW, MessageType::FromServer)?;
        let later = ServerMessageIdAllocator::new().next(LOCAL_NOW, 8, MessageType::FromServer)?;
        let reordered =
            ServerMessageIdAllocator::new().next(LOCAL_NOW, 4, MessageType::FromServer)?;
        let mut owner = owner(ServerTime::with_seed(0))?;
        assert_eq!(
            owner
                .receive_record(&record(42, first, 1), LOCAL_NOW)?
                .replay,
            ReplayDecision::Accepted
        );
        assert_eq!(
            owner
                .receive_record(&record(42, later, 1), LOCAL_NOW)?
                .replay,
            ReplayDecision::Accepted
        );
        assert_eq!(
            owner
                .receive_record(&record(42, reordered, 1), LOCAL_NOW)?
                .replay,
            ReplayDecision::Accepted
        );
        assert_eq!(
            owner
                .receive_record(&record(42, reordered, 1), LOCAL_NOW)?
                .replay,
            ReplayDecision::Duplicate
        );
        Ok(())
    }

    #[test]
    fn explicit_session_replacement_is_reconciled_and_atomic() -> Result<(), SessionError> {
        let msg_id = id_at(LOCAL_NOW, MessageType::FromServer)?;
        let mut owner = owner(ServerTime::with_seed(0))?;
        owner.receive_record(&record(42, msg_id, 1), LOCAL_NOW)?;
        owner.allocate_api_rpc(LOCAL_NOW, 0)?;
        let before = (
            owner.session_id(),
            owner.client_msg_id_last(),
            owner.content_message_count(),
            owner.replay_len(),
            owner.pending_ack_len(),
        );

        assert_eq!(
            owner.replace_with_new_session(43, ServerTime::with_seed(0), 0, false),
            Err(SessionError::PendingRequestsUnresolved)
        );
        assert_eq!(
            owner.replace_with_new_session(42, ServerTime::with_seed(0), 0, true),
            Err(SessionError::InvalidConfiguration)
        );
        assert_eq!(
            owner.replace_with_new_session(0, ServerTime::with_seed(0), 0, true),
            Err(SessionError::InvalidConfiguration)
        );
        assert_eq!(
            owner.replace_with_new_session(43, ServerTime::with_seed(0), -1, true),
            Err(SessionError::InvalidConfiguration)
        );
        assert_eq!(
            (
                owner.session_id(),
                owner.client_msg_id_last(),
                owner.content_message_count(),
                owner.replay_len(),
                owner.pending_ack_len(),
            ),
            before
        );

        owner.replace_with_new_session(43, ServerTime::with_seed(0), 0, true)?;
        assert_eq!(owner.session_id(), 43);
        assert_eq!(owner.client_msg_id_last(), 0);
        assert_eq!(owner.content_message_count(), 0);
        assert_eq!(owner.replay_len(), 0);
        assert_eq!(owner.pending_ack_len(), 0);
        let fresh = owner.allocate_api_rpc(LOCAL_NOW, 0)?;
        assert_eq!(fresh.session_id, 43);
        assert_eq!(fresh.seqno, 1);

        // The replacement retains the custom count threshold of two rather
        // than silently reverting to the default ACK configuration.
        let second_id =
            ServerMessageIdAllocator::new().next(LOCAL_NOW, 4, MessageType::FromServer)?;
        owner.receive_record(&record(43, msg_id, 1), LOCAL_NOW)?;
        let second = owner.receive_record(&record(43, second_id, 1), LOCAL_NOW)?;
        assert!(second.ack_update.batch.is_some());
        Ok(())
    }

    #[test]
    fn code_17_replacement_resets_clock_and_preserves_old_state_on_failure()
    -> Result<(), SessionError> {
        let old_msg_id = id_at(LOCAL_NOW, MessageType::FromServer)?;
        let notification_msg_id =
            id_at(LOCAL_NOW - 10 * NANOS_PER_SECOND, MessageType::FromServer)?;
        let notification = BadMsgNotification::new(4, 1, 17)?;
        let mut owner = owner(ServerTime::with_seed(0))?;
        owner.receive_record(&record(42, old_msg_id, 1), LOCAL_NOW)?;
        let before = (
            owner.session_id(),
            owner.replay_len(),
            owner.pending_ack_len(),
            owner.server_time().offset(),
        );

        assert_eq!(
            owner.replace_with_new_session_after_bad_message(
                &notification,
                notification_msg_id,
                43,
                LOCAL_NOW,
                false,
            ),
            Err(SessionError::PendingRequestsUnresolved)
        );
        let wrong_code = BadMsgNotification::new(4, 1, 16)?;
        assert_eq!(
            owner.replace_with_new_session_after_bad_message(
                &wrong_code,
                notification_msg_id,
                43,
                LOCAL_NOW,
                true,
            ),
            Err(SessionError::InvalidConfiguration)
        );
        let client_id = ((LOCAL_NOW / NANOS_PER_SECOND) << 32) | 4;
        assert_eq!(
            owner.replace_with_new_session_after_bad_message(
                &notification,
                client_id,
                43,
                LOCAL_NOW,
                true,
            ),
            Err(SessionError::Clock(MessageIdError::InvalidMessageType))
        );
        assert_eq!(
            (
                owner.session_id(),
                owner.replay_len(),
                owner.pending_ack_len(),
                owner.server_time().offset(),
            ),
            before
        );

        owner.replace_with_new_session_after_bad_message(
            &notification,
            notification_msg_id,
            43,
            LOCAL_NOW,
            true,
        )?;
        assert_eq!(owner.session_id(), 43);
        assert_eq!(owner.replay_len(), 0);
        assert_eq!(owner.pending_ack_len(), 0);
        assert_eq!(
            owner.server_time().server_now(LOCAL_NOW)?,
            message_creation_nanos(notification_msg_id)?
        );
        Ok(())
    }

    #[test]
    fn replay_window_is_bounded_in_the_session_owner() -> Result<(), SessionError> {
        let seconds = LOCAL_NOW / NANOS_PER_SECOND;
        let high = (seconds as u64) << 32;
        let mut owner = owner(ServerTime::with_seed(0))?;
        for index in 0..1_001_u64 {
            let msg_id = (high | (1 + index * 2)) as i64;
            let outcome = owner.receive_record(&record(42, msg_id, 1), LOCAL_NOW)?;
            assert_eq!(outcome.replay, ReplayDecision::Accepted);
        }
        let old = record(42, (high | 1) as i64, 1);
        assert_eq!(
            owner.receive_record(&old, LOCAL_NOW),
            Err(SessionError::Record(RecordError::ReplayTooOld))
        );
        Ok(())
    }

    #[test]
    fn rpc_response_commits_session_registry_and_tracker_together()
    -> Result<(), SessionResponseError> {
        let mut owner = owner(ServerTime::new()).expect("deterministic session owner");
        let mut tracker = rpc_tracker(1, 100);
        let mut registry = ResponseRegistry::new(42).expect("deterministic response registry");
        registry
            .register(&tracker, 1, ResponseDecoder::RpcError)
            .expect("register RPC response decoder");
        let msg_id = id_at(LOCAL_NOW, MessageType::FromServer).expect("server message ID");
        let record = service_record(42, msg_id, 1, rpc_result_body(100, &rpc_error_body()))
            .expect("RPC response record");

        let (receive, response) =
            owner.receive_rpc_response(&record, LOCAL_NOW, &mut registry, &mut tracker)?;
        assert_eq!(receive.replay, ReplayDecision::Accepted);
        assert!(receive.acknowledge);
        assert_eq!(response.request_id(), 1);
        assert_eq!(response.error().expect("RPC error").parameter(), Some(17));
        assert!(registry.is_empty());
        assert_eq!(
            tracker.get(1).map(|record| record.status()),
            Some(RequestStatus::Answered)
        );
        assert_eq!(owner.replay_len(), 1);
        assert_eq!(owner.pending_ack_len(), 1);
        Ok(())
    }

    #[test]
    fn malformed_rpc_response_does_not_commit_any_state() -> Result<(), SessionResponseError> {
        let mut owner = owner(ServerTime::new()).expect("deterministic session owner");
        let mut tracker = rpc_tracker(2, 104);
        let mut registry = ResponseRegistry::new(42).expect("deterministic response registry");
        registry
            .register(&tracker, 2, ResponseDecoder::RpcError)
            .expect("register RPC response decoder");
        let msg_id = id_at(LOCAL_NOW, MessageType::FromServer).expect("server message ID");
        let mut malformed_error = rpc_error_body();
        malformed_error.extend_from_slice(&[0; 4]);
        let malformed = service_record(42, msg_id, 1, rpc_result_body(104, &malformed_error))
            .expect("malformed RPC response record");
        let before = (
            owner.replay_len(),
            owner.pending_ack_len(),
            owner.server_time().is_observed(),
            registry.len(),
            tracker.get(2).map(|record| record.status()),
        );

        assert!(matches!(
            owner.receive_rpc_response(&malformed, LOCAL_NOW, &mut registry, &mut tracker),
            Err(SessionResponseError::Response(ResponseError::Service(
                ServiceError::Tl(TlError::TrailingBytes)
            )))
        ));
        assert_eq!(
            (
                owner.replay_len(),
                owner.pending_ack_len(),
                owner.server_time().is_observed(),
                registry.len(),
                tracker.get(2).map(|record| record.status()),
            ),
            before
        );

        // The failed attempt did not consume the replay ID or observe the
        // clock, so the same authenticated record can be retried validly.
        let valid = service_record(42, msg_id, 1, rpc_result_body(104, &rpc_error_body()))
            .expect("valid RPC response record");
        let (receive, _response) =
            owner.receive_rpc_response(&valid, LOCAL_NOW, &mut registry, &mut tracker)?;
        assert_eq!(receive.replay, ReplayDecision::Accepted);
        assert!(registry.is_empty());
        assert_eq!(
            tracker.get(2).map(|record| record.status()),
            Some(RequestStatus::Answered)
        );
        Ok(())
    }
}
