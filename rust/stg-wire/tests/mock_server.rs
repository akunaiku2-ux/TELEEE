#![forbid(unsafe_code)]

//! Deterministic Sans-I/O mock-server coverage for the existing wire/session
//! composition. These tests use no socket, OS randomness, or live Telegram DC.

use std::vec;

use stg_tl::{TL_VECTOR_CONSTRUCTOR_ID, TlError, TlString, Writer};
use stg_wire::Decoder;
use stg_wire::Transport;
use stg_wire::WireError;
use stg_wire::encode_intermediate;
use stg_wire::message_id::MessageIdError;
use stg_wire::message_id::MessageType;
use stg_wire::message_id::ServerMessageIdAllocator;
use stg_wire::message_id::ServerTime;
use stg_wire::mtproto::GZIP_PACKED_CONSTRUCTOR_ID;
use stg_wire::mtproto::GzipPacked;
use stg_wire::mtproto::MAX_CONTAINER_MESSAGES;
use stg_wire::mtproto::MSG_CONTAINER_CONSTRUCTOR_ID;
use stg_wire::mtproto::MtprotoError;
use stg_wire::mtproto::ReplayDecision;
use stg_wire::mtproto::RpcResult;
use stg_wire::mtproto::encode_gzip_packed;
use stg_wire::mtproto::encode_rpc_result;
use stg_wire::reconcile::ReconciliationAction;
use stg_wire::reconcile::plan_disconnect;
use stg_wire::record::AUTH_KEY_BYTES;
use stg_wire::record::AuthKey;
use stg_wire::record::DecryptedRecord;
use stg_wire::record::RECORD_HEADER_BYTES;
use stg_wire::record::RecordDirection;
use stg_wire::record::RecordError;
use stg_wire::record::RecordMessage;
use stg_wire::record::decrypt_record;
use stg_wire::record::encrypt_record;
use stg_wire::record::padding_len_for;
use stg_wire::request::RandomIdReconciliation;
use stg_wire::request::RequestError;
use stg_wire::request::RequestKind;
use stg_wire::request::RequestStatus;
use stg_wire::request::RequestTracker;
use stg_wire::request::RetryDecision;
use stg_wire::request::WriteOperation;
use stg_wire::response::ResponseDecoder;
use stg_wire::response::ResponseError;
use stg_wire::response::ResponseRegistry;
use stg_wire::rpc::RpcError;
use stg_wire::rpc::encode_rpc_error;
use stg_wire::service::BAD_MSG_NOTIFICATION_CONSTRUCTOR_ID;
use stg_wire::service::BAD_SERVER_SALT_CONSTRUCTOR_ID;
use stg_wire::service::BadMessageAction;
use stg_wire::service::BadMsgNotification;
use stg_wire::service::BadServerSalt;
use stg_wire::service::BadServerSaltAction;
use stg_wire::service::FUTURE_SALTS_CONSTRUCTOR_ID;
use stg_wire::service::MAX_SERVICE_IDS;
use stg_wire::service::MSG_RESEND_REQ_CONSTRUCTOR_ID;
use stg_wire::service::MSGS_ALL_INFO_CONSTRUCTOR_ID;
use stg_wire::service::MSGS_STATE_REQ_CONSTRUCTOR_ID;
use stg_wire::service::NEW_SESSION_CREATED_CONSTRUCTOR_ID;
use stg_wire::service::PING_CONSTRUCTOR_ID;
use stg_wire::service::ResendBudget;
use stg_wire::service::SeqNoPolicy;
use stg_wire::service::ServiceError;
use stg_wire::service::decode_bad_msg_notification;
use stg_wire::service::decode_bad_server_salt;
use stg_wire::service::decode_msg_resend_req;
use stg_wire::service::decode_msgs_ack;
use stg_wire::service::decode_msgs_state_req;
use stg_wire::service::encode_bad_msg_notification;
use stg_wire::service::encode_bad_server_salt;
use stg_wire::service::encode_msg_resend_req;
use stg_wire::service::encode_msgs_ack;
use stg_wire::service::encode_msgs_state_req;
use stg_wire::service::plan_bad_message;
use stg_wire::service::plan_bad_server_salt;
use stg_wire::service::seq_no_policy;
use stg_wire::service::validate_incoming_seq_no;
use stg_wire::service::validate_outgoing_seq_no;
use stg_wire::session::OutgoingHeaders;
use stg_wire::session::SessionError;
use stg_wire::session::SessionOwner;
use stg_wire::session::SessionResponseError;

const SESSION_ID: i64 = 42;
const LOCAL_NOW: i64 = 1_700_000_000_000_000_000;
const BODY: [u8; 4] = [0x11; 4];

#[derive(Debug)]
enum TestError {
    Wire(WireError),
    Record(RecordError),
    Session(SessionError),
    SessionResponse(SessionResponseError),
    Mtproto(MtprotoError),
    Message(MessageIdError),
    Service(ServiceError),
    Request(RequestError),
    Response(ResponseError),
}

macro_rules! impl_from_error {
    ($error:ty, $variant:ident) => {
        impl From<$error> for TestError {
            fn from(error: $error) -> Self {
                Self::$variant(error)
            }
        }
    };
}

impl_from_error!(WireError, Wire);
impl_from_error!(RecordError, Record);
impl_from_error!(SessionError, Session);
impl_from_error!(SessionResponseError, SessionResponse);
impl_from_error!(MtprotoError, Mtproto);
impl_from_error!(MessageIdError, Message);
impl_from_error!(ServiceError, Service);
impl_from_error!(RequestError, Request);
impl_from_error!(ResponseError, Response);

impl core::fmt::Display for TestError {
    fn fmt(&self, formatter: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            Self::Wire(error) => write!(formatter, "wire error: {error}"),
            Self::Record(error) => write!(formatter, "record error: {error}"),
            Self::Session(error) => write!(formatter, "session error: {error}"),
            Self::SessionResponse(error) => write!(formatter, "session response error: {error}"),
            Self::Mtproto(error) => write!(formatter, "MTProto error: {error}"),
            Self::Message(error) => write!(formatter, "message ID error: {error}"),
            Self::Service(error) => write!(formatter, "service error: {error}"),
            Self::Request(error) => write!(formatter, "request error: {error}"),
            Self::Response(error) => write!(formatter, "response error: {error}"),
        }
    }
}

/// A deterministic server-side codec owner. It allocates server IDs and
/// encrypts records with an injected key; it does not perform network I/O.
struct MockServer {
    key: AuthKey,
    ids: ServerMessageIdAllocator,
}

impl MockServer {
    fn new() -> Result<Self, TestError> {
        let mut value = [0_u8; AUTH_KEY_BYTES];
        for (index, byte) in value.iter_mut().enumerate() {
            *byte = index as u8;
        }
        Ok(Self {
            key: AuthKey::new(value, [50, 209, 88, 110, 164, 87, 223, 200])?,
            ids: ServerMessageIdAllocator::new(),
        })
    }

    fn envelope(&mut self, body: &[u8], seqno: i32) -> Result<Vec<u8>, TestError> {
        let msg_id = self.ids.next(LOCAL_NOW, 0, MessageType::FromServer)?;
        let padding_len = padding_len_for(body.len(), 0)?;
        let padding = vec![0xa5; padding_len];
        let message = RecordMessage::new(1, SESSION_ID, msg_id, seqno, body);
        Ok(encrypt_record(
            &self.key,
            RecordDirection::ServerToClient,
            &message,
            &padding,
        )?)
    }

    fn decrypt(&self, envelope: &[u8]) -> Result<DecryptedRecord, TestError> {
        Ok(decrypt_record(
            &self.key,
            RecordDirection::ServerToClient,
            envelope,
            SESSION_ID,
        )?)
    }

    fn client_envelope(&self, headers: OutgoingHeaders, body: &[u8]) -> Result<Vec<u8>, TestError> {
        let padding_len = padding_len_for(body.len(), 0)?;
        let padding = vec![0x5a; padding_len];
        let message =
            RecordMessage::new(1, headers.session_id, headers.msg_id, headers.seqno, body);
        Ok(encrypt_record(
            &self.key,
            RecordDirection::ClientToServer,
            &message,
            &padding,
        )?)
    }

    fn decrypt_client(&self, envelope: &[u8]) -> Result<DecryptedRecord, TestError> {
        Ok(decrypt_record(
            &self.key,
            RecordDirection::ClientToServer,
            envelope,
            SESSION_ID,
        )?)
    }
}

fn owner() -> Result<SessionOwner, TestError> {
    Ok(SessionOwner::with_ack_config(
        SESSION_ID,
        ServerTime::new(),
        0,
        2,
        2_000,
    )?)
}

fn connected_owner() -> Result<SessionOwner, TestError> {
    Ok(SessionOwner::with_ack_config(
        SESSION_ID,
        ServerTime::with_seed(0),
        0,
        2,
        2_000,
    )?)
}

fn send_client(
    server: &MockServer,
    session: &mut SessionOwner,
    tracker: &mut RequestTracker,
    request_id: u64,
    random_id: Option<i64>,
) -> Result<OutgoingHeaders, TestError> {
    let headers = session.allocate_api_rpc(LOCAL_NOW, 0)?;
    let envelope = server.client_envelope(headers, &BODY)?;
    let record = server.decrypt_client(&envelope)?;
    assert_eq!(record.session_id, headers.session_id);
    assert_eq!(record.msg_id, headers.msg_id);
    assert_eq!(record.seqno, headers.seqno);
    assert_eq!(record.body.as_slice(), &BODY[..]);
    tracker.mark_sent(
        request_id,
        SESSION_ID,
        headers.msg_id,
        headers.seqno,
        random_id,
    )?;
    Ok(headers)
}

fn rpc_state() -> Result<(RequestTracker, ResponseRegistry), TestError> {
    let mut tracker = RequestTracker::new(SESSION_ID, 3)?;
    tracker.enqueue(1, SESSION_ID, RequestKind::Idempotent, None)?;
    tracker.mark_sent(1, SESSION_ID, 100, 1, None)?;
    let mut registry = ResponseRegistry::new(SESSION_ID)?;
    registry.register(&tracker, 1, ResponseDecoder::RpcError)?;
    Ok((tracker, registry))
}

fn rpc_result_body(request_msg_id: i64) -> Result<Vec<u8>, TestError> {
    let error = RpcError::new(429, TlString::from_text("FLOOD_WAIT_17"));
    let error = encode_rpc_error(&error)?;
    Ok(encode_rpc_result(&RpcResult::new(request_msg_id, &error))?)
}

fn service_body(constructor_id: u32, fields: &[u8]) -> Vec<u8> {
    let mut body = Vec::new();
    body.extend_from_slice(&constructor_id.to_le_bytes());
    body.extend_from_slice(fields);
    body
}

fn fixture(
    build: impl FnOnce(&mut Writer) -> Result<(), TlError>,
) -> Result<Vec<u8>, ServiceError> {
    let mut writer = Writer::new();
    build(&mut writer)?;
    Ok(writer.into_inner())
}

fn all_info_fixture() -> Result<Vec<u8>, ServiceError> {
    fixture(|writer| {
        writer.write_u32(MSGS_ALL_INFO_CONSTRUCTOR_ID)?;
        writer.write_u32(TL_VECTOR_CONSTRUCTOR_ID)?;
        writer.write_vector_length(2)?;
        writer.write_i64(10)?;
        writer.write_i64(20)?;
        // Eight encoded bytes keep the complete record body 4-byte aligned.
        writer.write_string("info")?;
        Ok(())
    })
}

fn future_salts_fixture() -> Result<Vec<u8>, ServiceError> {
    fixture(|writer| {
        writer.write_u32(FUTURE_SALTS_CONSTRUCTOR_ID)?;
        writer.write_i64(10)?;
        writer.write_i32(100)?;
        // future_salts uses a bare vector of fixed-size future_salt bodies.
        writer.write_vector_length(2)?;
        for (valid_since, valid_until, salt) in
            [(90_i32, 110_i32, 7_i64), (120_i32, 130_i32, 8_i64)]
        {
            writer.write_i32(valid_since)?;
            writer.write_i32(valid_until)?;
            writer.write_i64(salt)?;
        }
        Ok(())
    })
}

/// Feeds one Intermediate frame one byte at a time, proving that no complete
/// record is exposed before its final fragment arrives.
fn frame_one(wire: &[u8]) -> Result<Vec<u8>, TestError> {
    let mut decoder = Decoder::new(Transport::Intermediate);
    let mut frames = Vec::new();
    for byte in wire {
        decoder.push(core::slice::from_ref(byte))?;
        if let Some(frame) = decoder.next_frame()? {
            frames.push(frame);
        }
    }
    assert_eq!(frames.len(), 1);
    assert_eq!(decoder.buffered_len(), 0);
    Ok(frames.pop().expect("one deterministic frame"))
}

fn receive_fragmented(server: &MockServer, envelope: &[u8]) -> Result<DecryptedRecord, TestError> {
    let wire = encode_intermediate(envelope)?;
    let frame = frame_one(&wire)?;
    server.decrypt(&frame)
}

fn assert_unreceived(session: &SessionOwner) {
    assert_eq!(session.replay_len(), 0);
    assert_eq!(session.pending_ack_len(), 0);
    assert!(!session.server_time().is_observed());
}

#[test]
fn fragmented_mock_server_rpc_response_commits_atomically() -> Result<(), TestError> {
    let mut server = MockServer::new()?;
    let (mut tracker, mut registry) = rpc_state()?;
    let body = rpc_result_body(100)?;
    let envelope = server.envelope(&body, 1)?;
    let record = receive_fragmented(&server, &envelope)?;
    let mut session = owner()?;

    let (receive, response) =
        session.receive_rpc_response(&record, LOCAL_NOW, &mut registry, &mut tracker)?;
    assert_eq!(receive.replay, ReplayDecision::Accepted);
    assert_eq!(response.request_id(), 1);
    assert_eq!(response.error().expect("RPC error").parameter(), Some(17));
    assert!(registry.is_empty());
    assert_eq!(
        tracker.get(1).map(|record| record.status()),
        Some(RequestStatus::Answered)
    );
    assert_eq!(session.replay_len(), 1);
    assert_eq!(session.pending_ack_len(), 1);
    Ok(())
}

#[test]
fn tampered_mock_server_record_is_rejected_before_session_mutation() -> Result<(), TestError> {
    let mut server = MockServer::new()?;
    let envelope = server.envelope(&BODY, 1)?;
    let wire = encode_intermediate(&envelope)?;
    let mut frame = frame_one(&wire)?;
    frame[RECORD_HEADER_BYTES + 28] ^= 1;

    assert!(matches!(
        server.decrypt(&frame),
        Err(TestError::Record(RecordError::MessageKeyMismatch))
    ));
    let session = owner()?;
    assert_unreceived(&session);
    Ok(())
}

#[test]
fn mock_server_replay_window_rejects_old_encrypted_record() -> Result<(), TestError> {
    let mut server = MockServer::new()?;
    let mut session = owner()?;
    let mut first = None;
    let mut latest = None;

    for index in 0..1_001_u64 {
        let envelope = server.envelope(&BODY, 1)?;
        let record = server.decrypt(&envelope)?;
        if index == 0 {
            first = Some(record.clone());
        }
        latest = Some(record.clone());
        assert_eq!(
            session.receive_record(&record, LOCAL_NOW)?.replay,
            ReplayDecision::Accepted
        );
    }

    let duplicate = session.receive_record(
        latest.as_ref().expect("latest mock-server record"),
        LOCAL_NOW,
    )?;
    assert_eq!(duplicate.replay, ReplayDecision::Duplicate);
    assert!(matches!(
        session.receive_record(first.as_ref().expect("first mock-server record"), LOCAL_NOW),
        Err(SessionError::Record(RecordError::ReplayTooOld))
    ));
    assert!(session.replay_len() <= 1_000);
    Ok(())
}

#[test]
fn mock_server_wrapper_limits_and_unknown_constructors_do_not_commit() -> Result<(), TestError> {
    let mut server = MockServer::new()?;
    let mut session = owner()?;

    let gzip_body = encode_gzip_packed(&GzipPacked::new(include_bytes!(
        "fixtures/gzip-32mib-over.bin"
    )))?;
    let gzip_envelope = server.envelope(&gzip_body, 2)?;
    let gzip_record = server.decrypt(&gzip_envelope)?;
    assert!(matches!(
        session.receive_service_record(&gzip_record, GZIP_PACKED_CONSTRUCTOR_ID, LOCAL_NOW),
        Err(SessionError::Service(ServiceError::Protocol(
            MtprotoError::GzipTooLarge
        )))
    ));
    assert_unreceived(&session);

    let mut container_body = Vec::new();
    container_body.extend_from_slice(&MSG_CONTAINER_CONSTRUCTOR_ID.to_le_bytes());
    container_body.extend_from_slice(&((MAX_CONTAINER_MESSAGES + 1) as u32).to_le_bytes());
    let container_envelope = server.envelope(&container_body, 2)?;
    let container_record = server.decrypt(&container_envelope)?;
    assert!(matches!(
        session.receive_service_record(&container_record, MSG_CONTAINER_CONSTRUCTOR_ID, LOCAL_NOW),
        Err(SessionError::Service(ServiceError::Protocol(
            MtprotoError::TooManyMessages
        )))
    ));
    assert_unreceived(&session);

    let unknown_envelope = server.envelope(&BODY, 1)?;
    let unknown_record = server.decrypt(&unknown_envelope)?;
    assert!(matches!(
        session.receive_service_record(&unknown_record, 0x1234_5678, LOCAL_NOW),
        Err(SessionError::Service(ServiceError::UnsupportedConstructor(
            0x1234_5678
        )))
    ));
    assert_unreceived(&session);
    Ok(())
}

#[test]
fn reconnect_idempotent_retry_refreshes_response_correlation() -> Result<(), TestError> {
    let mut server = MockServer::new()?;
    let mut session = connected_owner()?;
    let mut tracker = RequestTracker::new(SESSION_ID, 2)?;
    tracker.enqueue(1, SESSION_ID, RequestKind::Idempotent, None)?;
    let initial = send_client(&server, &mut session, &mut tracker, 1, None)?;
    let mut registry = ResponseRegistry::new(SESSION_ID)?;
    registry.register(&tracker, 1, ResponseDecoder::RpcError)?;

    let plan = plan_disconnect(&tracker, SESSION_ID, 4)?;
    assert_eq!(
        plan.actions(),
        &[ReconciliationAction::ResendRequired {
            request_id: 1,
            random_id: None,
        }]
    );

    // A plan is not permission to send. The caller must authorize one retry,
    // allocate fresh headers, and only then record the attempted send.
    let unauthorized = session.allocate_api_rpc(LOCAL_NOW, 0)?;
    assert_eq!(
        tracker.mark_sent(1, SESSION_ID, unauthorized.msg_id, unauthorized.seqno, None,),
        Err(RequestError::RetryNotAuthorized)
    );
    assert_eq!(tracker.authorize_retry(1)?, RetryDecision::Resend);
    let retry = send_client(&server, &mut session, &mut tracker, 1, None)?;
    assert!(retry.msg_id > initial.msg_id);
    assert_eq!(tracker.get(1).map(|record| record.attempts()), Some(2));
    assert_eq!(
        plan_disconnect(&tracker, SESSION_ID, 4)?.actions(),
        &[ReconciliationAction::RetryExhausted { request_id: 1 }]
    );

    // The old registration remains stale after retry. A response for the old
    // client msg_id must not commit owner, registry, or tracker state.
    let stale_envelope = server.envelope(&rpc_result_body(initial.msg_id)?, 1)?;
    let stale_record = server.decrypt(&stale_envelope)?;
    let before = (
        session.replay_len(),
        session.pending_ack_len(),
        session.client_msg_id_last(),
        session.server_time().is_observed(),
        registry.len(),
        tracker.get(1).map(|record| record.status()),
    );
    assert!(matches!(
        session.receive_rpc_response(&stale_record, LOCAL_NOW, &mut registry, &mut tracker),
        Err(SessionResponseError::Response(
            ResponseError::RequestMsgIdMismatch { request_id: 1, .. }
        ))
    ));
    assert_eq!(
        (
            session.replay_len(),
            session.pending_ack_len(),
            session.client_msg_id_last(),
            session.server_time().is_observed(),
            registry.len(),
            tracker.get(1).map(|record| record.status()),
        ),
        before
    );

    registry.unregister(1)?;
    registry.register(&tracker, 1, ResponseDecoder::RpcError)?;
    let current_envelope = server.envelope(&rpc_result_body(retry.msg_id)?, 1)?;
    let current_record = server.decrypt(&current_envelope)?;
    let (receive, response) =
        session.receive_rpc_response(&current_record, LOCAL_NOW, &mut registry, &mut tracker)?;
    assert_eq!(receive.replay, ReplayDecision::Accepted);
    assert_eq!(response.request_msg_id(), retry.msg_id);
    assert!(registry.is_empty());
    assert_eq!(
        tracker.get(1).map(|record| record.status()),
        Some(RequestStatus::Answered)
    );
    assert_eq!(session.replay_len(), 1);
    Ok(())
}

#[test]
fn reconnect_non_idempotent_retry_reconciles_random_id_each_attempt() -> Result<(), TestError> {
    const RANDOM_ID: i64 = 0x1122_3344_5566_7788;

    let server = MockServer::new()?;
    let mut session = connected_owner()?;
    let mut tracker = RequestTracker::new(SESSION_ID, 3)?;
    tracker.enqueue(
        2,
        SESSION_ID,
        RequestKind::NonIdempotent(WriteOperation::SendMessage),
        Some(RANDOM_ID),
    )?;
    let initial = send_client(&server, &mut session, &mut tracker, 2, Some(RANDOM_ID))?;

    assert_eq!(
        plan_disconnect(&tracker, SESSION_ID, 4)?.actions(),
        &[ReconciliationAction::ReconcileRandomId {
            request_id: 2,
            random_id: RANDOM_ID,
        }]
    );
    let unauthorized = session.allocate_api_rpc(LOCAL_NOW, 0)?;
    assert_eq!(
        tracker.mark_sent(
            2,
            SESSION_ID,
            unauthorized.msg_id,
            unauthorized.seqno,
            Some(RANDOM_ID),
        ),
        Err(RequestError::RetryNotAuthorized)
    );

    tracker.confirm_random_id_reconciliation(2, RANDOM_ID, RandomIdReconciliation::NotFound)?;
    assert_eq!(
        plan_disconnect(&tracker, SESSION_ID, 4)?.actions(),
        &[ReconciliationAction::ResendRequired {
            request_id: 2,
            random_id: Some(RANDOM_ID),
        }]
    );
    assert_eq!(tracker.authorize_retry(2)?, RetryDecision::Resend);
    let retry = send_client(&server, &mut session, &mut tracker, 2, Some(RANDOM_ID))?;
    assert!(retry.msg_id > initial.msg_id);
    assert_eq!(
        tracker.get(2).and_then(|record| record.random_id()),
        Some(RANDOM_ID)
    );
    assert_eq!(
        tracker.get(2).and_then(|record| record.reconciliation()),
        None
    );

    // A successful retry consumes the prior NotFound result. The next attempt
    // must be looked up again; Found then forbids another blind retransmission.
    assert_eq!(
        plan_disconnect(&tracker, SESSION_ID, 4)?.actions(),
        &[ReconciliationAction::ReconcileRandomId {
            request_id: 2,
            random_id: RANDOM_ID,
        }]
    );
    tracker.confirm_random_id_reconciliation(2, RANDOM_ID, RandomIdReconciliation::Found)?;
    assert_eq!(
        plan_disconnect(&tracker, SESSION_ID, 4)?.actions(),
        &[ReconciliationAction::HoldForAnswer { request_id: 2 }]
    );
    assert_eq!(
        tracker.authorize_retry(2),
        Err(RequestError::RandomIdAlreadyPresent)
    );
    assert_eq!(
        tracker.get(2).map(|record| record.status()),
        Some(RequestStatus::Sent)
    );
    assert_eq!(tracker.get(2).map(|record| record.attempts()), Some(2));
    Ok(())
}

#[test]
fn mock_server_ack_batch_and_duplicate_repair_round_trip() -> Result<(), TestError> {
    let mut server = MockServer::new()?;
    let mut session = owner()?;

    let first_envelope = server.envelope(&BODY, 1)?;
    let first = server.decrypt(&first_envelope)?;
    let first_id = first.msg_id;
    let first_receive = session.receive_record(&first, LOCAL_NOW)?;
    assert_eq!(first_receive.replay, ReplayDecision::Accepted);
    assert!(first_receive.acknowledge);
    assert!(first_receive.ack_update.batch.is_none());
    assert_eq!(session.pending_ack_len(), 1);

    let second_envelope = server.envelope(&BODY, 1)?;
    let second = server.decrypt(&second_envelope)?;
    let second_id = second.msg_id;
    let second_receive = session.receive_record(&second, LOCAL_NOW)?;
    let batch = second_receive
        .ack_update
        .batch
        .expect("two content-related records reach the count threshold");
    let expected_ids = vec![first_id, second_id];
    assert_eq!(batch.session_id, SESSION_ID);
    assert_eq!(batch.msg_ids, expected_ids);
    assert_eq!(session.pending_ack_len(), 0);

    let encoded = encode_msgs_ack(&batch.msg_ids)?;
    assert_eq!(decode_msgs_ack(&encoded)?, expected_ids);

    // A duplicate is not dispatched again, but its content-related parity still
    // queues a repair ACK after the previous batch was taken.
    let duplicate = session.receive_record(&first, LOCAL_NOW)?;
    assert_eq!(duplicate.replay, ReplayDecision::Duplicate);
    assert!(duplicate.acknowledge);
    assert_eq!(session.pending_ack_len(), 1);
    let repair = session
        .take_ack_batch(LOCAL_NOW)?
        .expect("duplicate repair ACK is pending");
    assert_eq!(repair.session_id, SESSION_ID);
    assert_eq!(repair.msg_ids, vec![first_id]);
    assert_eq!(session.pending_ack_len(), 0);
    Ok(())
}

#[test]
fn mock_server_service_ack_exceptions_and_malformed_body_are_atomic() -> Result<(), TestError> {
    let mut server = MockServer::new()?;
    let mut session = owner()?;

    let mut created_fields = Vec::new();
    created_fields.extend_from_slice(&1_i64.to_le_bytes());
    created_fields.extend_from_slice(&2_i64.to_le_bytes());
    created_fields.extend_from_slice(&3_i64.to_le_bytes());
    let created_body = service_body(NEW_SESSION_CREATED_CONSTRUCTOR_ID, &created_fields);
    let created_envelope = server.envelope(&created_body, 2)?;
    let created = server.decrypt(&created_envelope)?;
    let created_id = created.msg_id;
    let created_receive =
        session.receive_service_record(&created, NEW_SESSION_CREATED_CONSTRUCTOR_ID, LOCAL_NOW)?;
    assert_eq!(created_receive.replay, ReplayDecision::Accepted);
    assert!(created_receive.acknowledge);
    assert!(created_receive.ack_update.batch.is_none());
    assert_eq!(session.pending_ack_len(), 1);

    // Constructor policy overrides parity: ping is never acknowledged here,
    // even when its outer seq_no is odd.
    let ping_body = service_body(PING_CONSTRUCTOR_ID, &7_i64.to_le_bytes());
    let ping_envelope = server.envelope(&ping_body, 1)?;
    let ping = server.decrypt(&ping_envelope)?;
    let ping_receive = session.receive_service_record(&ping, PING_CONSTRUCTOR_ID, LOCAL_NOW)?;
    assert_eq!(ping_receive.replay, ReplayDecision::Accepted);
    assert!(!ping_receive.acknowledge);
    assert!(ping_receive.ack_update.batch.is_none());
    assert_eq!(session.pending_ack_len(), 1);

    assert!(session.flush_due(LOCAL_NOW + 1_999_999_999)?.is_none());
    let due = session
        .flush_due(LOCAL_NOW + 2_000_000_000)?
        .expect("the first pending service ACK reaches the flush interval");
    assert_eq!(due.session_id, SESSION_ID);
    assert_eq!(due.msg_ids, vec![created_id]);
    assert_eq!(session.pending_ack_len(), 0);

    // A malformed service body is rejected before clock, replay, ACK, or
    // outgoing allocation state can be observed or changed.
    let malformed_body = NEW_SESSION_CREATED_CONSTRUCTOR_ID.to_le_bytes().to_vec();
    let malformed_envelope = server.envelope(&malformed_body, 2)?;
    let malformed = server.decrypt(&malformed_envelope)?;
    let before = (
        session.replay_len(),
        session.pending_ack_len(),
        session.server_time().offset(),
        session.client_msg_id_last(),
        session.content_message_count(),
    );
    assert!(matches!(
        session.receive_service_record(&malformed, NEW_SESSION_CREATED_CONSTRUCTOR_ID, LOCAL_NOW,),
        Err(SessionError::Service(ServiceError::Tl(_)))
    ));
    assert_eq!(
        (
            session.replay_len(),
            session.pending_ack_len(),
            session.server_time().offset(),
            session.client_msg_id_last(),
            session.content_message_count(),
        ),
        before
    );
    Ok(())
}

#[test]
fn mock_server_bad_message_is_caller_owned_and_fail_closed() -> Result<(), TestError> {
    let mut server = MockServer::new()?;
    let mut session = owner()?;

    let notification = BadMsgNotification::new(4, 1, 64)?;
    let body = encode_bad_msg_notification(&notification)?;
    let envelope = server.envelope(&body, 2)?;
    let record = server.decrypt(&envelope)?;
    let received =
        session.receive_service_record(&record, BAD_MSG_NOTIFICATION_CONSTRUCTOR_ID, LOCAL_NOW)?;
    assert_eq!(received.replay, ReplayDecision::Accepted);
    assert!(!received.acknowledge);
    assert!(received.ack_update.batch.is_none());
    assert_eq!(session.pending_ack_len(), 0);

    let decoded = decode_bad_msg_notification(&record.body)?;
    assert_eq!(decoded, notification);
    assert_eq!(
        plan_bad_message(&decoded)?,
        BadMessageAction::SplitContainerAndResendOnce
    );
    let mut budget = ResendBudget::for_bad_message(&decoded)?;
    assert_eq!(budget.remaining(), 1);
    budget.consume()?;
    assert_eq!(budget.remaining(), 0);
    assert_eq!(budget.consume(), Err(ServiceError::RetryLimitExceeded));

    // Code 17 requires a new session, not an in-session resend budget. This
    // test only inspects the plan; it does not replace the session or resend.
    let new_session_notification = BadMsgNotification::new(4, 1, 17)?;
    assert_eq!(
        plan_bad_message(&new_session_notification)?,
        BadMessageAction::SynchronizeTimeAndNewSession
    );
    assert_eq!(
        ResendBudget::for_bad_message(&new_session_notification).err(),
        Some(ServiceError::InvalidConfiguration)
    );

    // Unsupported codes fail during service-body validation, before the new
    // record can observe the clock or alter replay, ACK, or session state.
    let unsupported = BadMsgNotification::new(4, 1, 999)?;
    let unsupported_body = encode_bad_msg_notification(&unsupported)?;
    let unsupported_envelope = server.envelope(&unsupported_body, 2)?;
    let unsupported_record = server.decrypt(&unsupported_envelope)?;
    let before = (
        session.session_id(),
        session.replay_len(),
        session.pending_ack_len(),
        session.server_time().offset(),
        session.client_msg_id_last(),
        session.content_message_count(),
    );
    assert!(matches!(
        session.receive_service_record(
            &unsupported_record,
            BAD_MSG_NOTIFICATION_CONSTRUCTOR_ID,
            LOCAL_NOW,
        ),
        Err(SessionError::Service(
            ServiceError::UnsupportedBadMessageCode(999)
        ))
    ));
    assert_eq!(
        (
            session.session_id(),
            session.replay_len(),
            session.pending_ack_len(),
            session.server_time().offset(),
            session.client_msg_id_last(),
            session.content_message_count(),
        ),
        before
    );
    Ok(())
}

#[test]
fn mock_server_bad_server_salt_is_caller_owned_and_fail_closed() -> Result<(), TestError> {
    let mut server = MockServer::new()?;
    let mut session = owner()?;

    let notification = BadServerSalt::new(4, 1, 48, 99)?;
    let body = encode_bad_server_salt(&notification)?;
    let envelope = server.envelope(&body, 2)?;
    let record = server.decrypt(&envelope)?;
    let received =
        session.receive_service_record(&record, BAD_SERVER_SALT_CONSTRUCTOR_ID, LOCAL_NOW)?;
    assert_eq!(received.replay, ReplayDecision::Accepted);
    assert!(!received.acknowledge);
    assert!(received.ack_update.batch.is_none());
    assert_eq!(session.pending_ack_len(), 0);

    let decoded = decode_bad_server_salt(&record.body)?;
    assert_eq!(decoded, notification);

    // The recent-send lookup is caller-owned. An unmatched notification is
    // ignored; a match produces a plan only, never an automatic salt update or
    // resend in this test.
    assert_eq!(
        plan_bad_server_salt(&decoded, false)?,
        BadServerSaltAction::Ignore
    );
    assert_eq!(
        plan_bad_server_salt(&decoded, true)?,
        BadServerSaltAction::UpdateSaltAndResend(99)
    );

    // The service validator uses an unmatched lookup only to validate the
    // notification code. An unsupported code must be rejected before any
    // receive or session state is committed.
    let unsupported = BadServerSalt::new(4, 1, 20, 99)?;
    let unsupported_body = encode_bad_server_salt(&unsupported)?;
    let unsupported_envelope = server.envelope(&unsupported_body, 2)?;
    let unsupported_record = server.decrypt(&unsupported_envelope)?;
    let before = (
        session.session_id(),
        session.replay_len(),
        session.pending_ack_len(),
        session.server_time().offset(),
        session.client_msg_id_last(),
        session.content_message_count(),
    );
    assert!(matches!(
        session.receive_service_record(
            &unsupported_record,
            BAD_SERVER_SALT_CONSTRUCTOR_ID,
            LOCAL_NOW,
        ),
        Err(SessionError::Service(
            ServiceError::UnsupportedBadMessageCode(20)
        ))
    ));
    assert_eq!(
        (
            session.session_id(),
            session.replay_len(),
            session.pending_ack_len(),
            session.server_time().offset(),
            session.client_msg_id_last(),
            session.content_message_count(),
        ),
        before
    );
    Ok(())
}

#[test]
fn mock_server_service_id_vectors_round_trip_and_policies() -> Result<(), TestError> {
    fn check_valid(
        server: &mut MockServer,
        constructor_id: u32,
        encode: fn(&[i64]) -> Result<Vec<u8>, ServiceError>,
        decode: fn(&[u8]) -> Result<Vec<i64>, ServiceError>,
        outgoing_policy: SeqNoPolicy,
    ) -> Result<(), TestError> {
        let ids = vec![4, 8, 12];
        let body = encode(&ids)?;
        assert_eq!(body.len(), 12 + ids.len() * 8);
        assert_eq!(&body[..4], &constructor_id.to_le_bytes());
        assert_eq!(&body[4..8], &TL_VECTOR_CONSTRUCTOR_ID.to_le_bytes());
        assert_eq!(&body[8..12], &(ids.len() as i32).to_le_bytes());
        for (index, id) in ids.iter().enumerate() {
            let offset = 12 + index * 8;
            assert_eq!(&body[offset..offset + 8], &id.to_le_bytes());
        }
        assert_eq!(decode(&body)?, ids);

        assert_eq!(seq_no_policy(constructor_id), Ok(outgoing_policy));
        assert_eq!(validate_incoming_seq_no(constructor_id, 2), Ok(false));
        assert_eq!(validate_incoming_seq_no(constructor_id, 1), Ok(true));
        assert_eq!(
            validate_incoming_seq_no(constructor_id, -1),
            Err(ServiceError::InvalidSeqNo)
        );
        match outgoing_policy {
            SeqNoPolicy::NonContentRelated => {
                assert_eq!(validate_outgoing_seq_no(constructor_id, 2), Ok(()));
                assert_eq!(
                    validate_outgoing_seq_no(constructor_id, 1),
                    Err(ServiceError::InvalidSeqNo)
                );
            }
            SeqNoPolicy::Either => {
                assert_eq!(validate_outgoing_seq_no(constructor_id, 1), Ok(()));
                assert_eq!(validate_outgoing_seq_no(constructor_id, 2), Ok(()));
            }
            _ => panic!("unexpected policy for {constructor_id:#x}"),
        }

        let mut session = owner()?;
        for (seqno, acknowledge, pending) in [(2_i32, false, 0_usize), (1_i32, true, 1_usize)] {
            let envelope = server.envelope(&body, seqno)?;
            let record = server.decrypt(&envelope)?;
            let received = session.receive_service_record(&record, constructor_id, LOCAL_NOW)?;
            assert_eq!(received.replay, ReplayDecision::Accepted);
            assert_eq!(received.acknowledge, acknowledge);
            assert!(received.ack_update.batch.is_none());
            assert_eq!(session.pending_ack_len(), pending);
            assert_eq!(decode(&record.body)?, ids);
        }
        Ok(())
    }

    let mut server = MockServer::new()?;
    check_valid(
        &mut server,
        MSGS_STATE_REQ_CONSTRUCTOR_ID,
        encode_msgs_state_req,
        decode_msgs_state_req,
        SeqNoPolicy::NonContentRelated,
    )?;
    check_valid(
        &mut server,
        MSG_RESEND_REQ_CONSTRUCTOR_ID,
        encode_msg_resend_req,
        decode_msg_resend_req,
        SeqNoPolicy::Either,
    )?;
    Ok(())
}

#[test]
fn mock_server_service_id_vectors_reject_bad_input_atomically() -> Result<(), TestError> {
    fn check_rejections(
        server: &mut MockServer,
        constructor_id: u32,
        encode: fn(&[i64]) -> Result<Vec<u8>, ServiceError>,
        decode: fn(&[u8]) -> Result<Vec<i64>, ServiceError>,
    ) -> Result<(), TestError> {
        let valid = encode(&[4])?;
        assert_eq!(
            decode(&valid[..3]),
            Err(ServiceError::Tl(TlError::UnexpectedEof))
        );
        assert_eq!(encode(&[0]), Err(ServiceError::InvalidMessageId));
        assert_eq!(
            encode(&vec![4; MAX_SERVICE_IDS + 1]),
            Err(ServiceError::TooManyIds)
        );

        // All bodies below remain valid MTProto record bodies so the same
        // fixtures exercise both the standalone codec and service validation.
        let malformed = valid[..4].to_vec();
        let mut truncated = valid.clone();
        truncated.truncate(truncated.len() - 4);
        let mut bare_vector = valid[..4].to_vec();
        bare_vector.extend_from_slice(&1_i32.to_le_bytes());
        bare_vector.extend_from_slice(&4_i64.to_le_bytes());
        let mut trailing = valid.clone();
        trailing.extend_from_slice(&[0_u8; 4]);
        let mut oversized = Vec::new();
        oversized.extend_from_slice(&constructor_id.to_le_bytes());
        oversized.extend_from_slice(&TL_VECTOR_CONSTRUCTOR_ID.to_le_bytes());
        oversized.extend_from_slice(&((MAX_SERVICE_IDS + 1) as i32).to_le_bytes());
        let mut nonpositive = valid.clone();
        let id_offset = nonpositive.len() - 8;
        nonpositive[id_offset..].copy_from_slice(&0_i64.to_le_bytes());

        let unexpected_eof = ServiceError::Tl(TlError::UnexpectedEof);
        let bad_vector_constructor = ServiceError::InvalidConstructor {
            expected: TL_VECTOR_CONSTRUCTOR_ID,
            actual: 1,
        };
        let cases = [
            (malformed, unexpected_eof, unexpected_eof),
            (truncated, unexpected_eof, unexpected_eof),
            (bare_vector, bad_vector_constructor, bad_vector_constructor),
            (
                trailing,
                ServiceError::Tl(TlError::TrailingBytes),
                ServiceError::Tl(TlError::TrailingBytes),
            ),
            (
                oversized,
                ServiceError::TooManyIds,
                ServiceError::TooManyIds,
            ),
            (
                nonpositive,
                ServiceError::InvalidMessageId,
                ServiceError::InvalidMessageId,
            ),
        ];

        let mut session = owner()?;
        let snapshot = |session: &SessionOwner| {
            (
                session.session_id(),
                session.replay_len(),
                session.pending_ack_len(),
                session.server_time().offset(),
                session.server_time().is_observed(),
                session.client_msg_id_last(),
                session.server_msg_id_last(),
                session.content_message_count(),
            )
        };
        let before = snapshot(&session);
        for (body, codec_error, service_error) in cases {
            assert_eq!(decode(&body), Err(codec_error));
            let envelope = server.envelope(&body, 2)?;
            let record = server.decrypt(&envelope)?;
            let result = session.receive_service_record(&record, constructor_id, LOCAL_NOW);
            assert!(matches!(result, Err(SessionError::Service(error)) if error == service_error));
            assert_eq!(snapshot(&session), before);
        }
        Ok(())
    }

    let mut server = MockServer::new()?;
    check_rejections(
        &mut server,
        MSGS_STATE_REQ_CONSTRUCTOR_ID,
        encode_msgs_state_req,
        decode_msgs_state_req,
    )?;
    check_rejections(
        &mut server,
        MSG_RESEND_REQ_CONSTRUCTOR_ID,
        encode_msg_resend_req,
        decode_msg_resend_req,
    )?;
    Ok(())
}

#[test]
fn mock_server_info_and_future_salts_valid_and_never_ack() -> Result<(), TestError> {
    fn check_valid(
        server: &mut MockServer,
        constructor_id: u32,
        body: &[u8],
    ) -> Result<(), TestError> {
        assert_eq!(seq_no_policy(constructor_id), Ok(SeqNoPolicy::Unverified));
        assert_eq!(validate_incoming_seq_no(constructor_id, 1), Ok(false));
        assert_eq!(validate_incoming_seq_no(constructor_id, 2), Ok(false));
        assert_eq!(
            validate_outgoing_seq_no(constructor_id, 1),
            Err(ServiceError::UnverifiedConstructor(constructor_id))
        );

        let mut session = owner()?;
        for seqno in [1_i32, 2_i32] {
            let envelope = server.envelope(body, seqno)?;
            let record = server.decrypt(&envelope)?;
            let received = session.receive_service_record(&record, constructor_id, LOCAL_NOW)?;
            assert_eq!(received.replay, ReplayDecision::Accepted);
            assert!(!received.acknowledge);
            assert!(received.ack_update.batch.is_none());
            assert_eq!(session.pending_ack_len(), 0);
        }
        Ok(())
    }

    let all_info = all_info_fixture()?;
    assert_eq!(all_info.len(), 36);
    assert_eq!(&all_info[..4], &MSGS_ALL_INFO_CONSTRUCTOR_ID.to_le_bytes());
    assert_eq!(&all_info[4..8], &TL_VECTOR_CONSTRUCTOR_ID.to_le_bytes());
    assert_eq!(&all_info[8..12], &2_i32.to_le_bytes());
    assert_eq!(&all_info[12..20], &10_i64.to_le_bytes());
    assert_eq!(&all_info[20..28], &20_i64.to_le_bytes());
    assert_eq!(&all_info[28..], &[4, b'i', b'n', b'f', b'o', 0, 0, 0]);

    let future_salts = future_salts_fixture()?;
    assert_eq!(future_salts.len(), 52);
    assert_eq!(&future_salts[..4], &FUTURE_SALTS_CONSTRUCTOR_ID.to_le_bytes());
    assert_eq!(&future_salts[4..12], &10_i64.to_le_bytes());
    assert_eq!(&future_salts[12..16], &100_i32.to_le_bytes());
    // The count is bare; there is no TL vector constructor at this offset.
    assert_eq!(&future_salts[16..20], &2_i32.to_le_bytes());
    assert_eq!(&future_salts[20..24], &90_i32.to_le_bytes());
    assert_eq!(&future_salts[24..28], &110_i32.to_le_bytes());
    assert_eq!(&future_salts[28..36], &7_i64.to_le_bytes());
    assert_eq!(&future_salts[36..40], &120_i32.to_le_bytes());
    assert_eq!(&future_salts[40..44], &130_i32.to_le_bytes());
    assert_eq!(&future_salts[44..52], &8_i64.to_le_bytes());

    let mut server = MockServer::new()?;
    check_valid(&mut server, MSGS_ALL_INFO_CONSTRUCTOR_ID, &all_info)?;
    check_valid(&mut server, FUTURE_SALTS_CONSTRUCTOR_ID, &future_salts)?;
    Ok(())
}

#[test]
fn mock_server_info_and_future_salts_reject_bad_input_atomically() -> Result<(), TestError> {
    fn check_rejections(
        server: &mut MockServer,
        constructor_id: u32,
        cases: Vec<(Vec<u8>, ServiceError)>,
    ) -> Result<(), TestError> {
        let mut session = owner()?;
        let snapshot = |session: &SessionOwner| {
            (
                session.session_id(),
                session.replay_len(),
                session.pending_ack_len(),
                session.server_time().offset(),
                session.server_time().is_observed(),
                session.client_msg_id_last(),
                session.server_msg_id_last(),
                session.content_message_count(),
            )
        };
        let before = snapshot(&session);
        for (body, expected) in cases {
            let envelope = server.envelope(&body, 2)?;
            let record = server.decrypt(&envelope)?;
            let result = session.receive_service_record(&record, constructor_id, LOCAL_NOW);
            assert!(
                matches!(result, Err(SessionError::Service(error)) if error == expected)
            );
            assert_eq!(snapshot(&session), before);
        }
        Ok(())
    }

    let mut server = MockServer::new()?;

    let valid = all_info_fixture()?;
    let mut missing_string = valid.clone();
    missing_string.truncate(28);
    let mut truncated = valid.clone();
    truncated.truncate(20);
    let bare_vector = fixture(|writer| {
        writer.write_u32(MSGS_ALL_INFO_CONSTRUCTOR_ID)?;
        writer.write_vector_length(1)?;
        writer.write_i64(10)?;
        writer.write_string("info")?;
        Ok(())
    })?;
    let nonpositive = fixture(|writer| {
        writer.write_u32(MSGS_ALL_INFO_CONSTRUCTOR_ID)?;
        writer.write_u32(TL_VECTOR_CONSTRUCTOR_ID)?;
        writer.write_vector_length(1)?;
        writer.write_i64(0)?;
        writer.write_string("info")?;
        Ok(())
    })?;
    let oversized = fixture(|writer| {
        writer.write_u32(MSGS_ALL_INFO_CONSTRUCTOR_ID)?;
        writer.write_u32(TL_VECTOR_CONSTRUCTOR_ID)?;
        writer.write_vector_length(MAX_SERVICE_IDS + 1)?;
        writer.write_string("info")?;
        Ok(())
    })?;
    let mut trailing = valid.clone();
    trailing.extend_from_slice(&[0_u8; 4]);
    let unexpected_eof = ServiceError::Tl(TlError::UnexpectedEof);
    check_rejections(
        &mut server,
        MSGS_ALL_INFO_CONSTRUCTOR_ID,
        vec![
            (missing_string, unexpected_eof),
            (truncated, unexpected_eof),
            (
                bare_vector,
                ServiceError::InvalidConstructor {
                    expected: TL_VECTOR_CONSTRUCTOR_ID,
                    actual: 1,
                },
            ),
            (nonpositive, ServiceError::InvalidMessageId),
            (oversized, ServiceError::TooManyIds),
            (trailing, ServiceError::Tl(TlError::TrailingBytes)),
        ],
    )?;

    let valid = future_salts_fixture()?;
    let missing_vector = valid[..16].to_vec();
    let mut truncated = valid.clone();
    truncated.truncate(truncated.len() - 4);
    let boxed_vector = fixture(|writer| {
        writer.write_u32(FUTURE_SALTS_CONSTRUCTOR_ID)?;
        writer.write_i64(10)?;
        writer.write_i32(100)?;
        writer.write_u32(TL_VECTOR_CONSTRUCTOR_ID)?;
        writer.write_vector_length(1)?;
        writer.write_i32(90)?;
        writer.write_i32(110)?;
        writer.write_i64(7)?;
        Ok(())
    })?;
    let nonpositive = fixture(|writer| {
        writer.write_u32(FUTURE_SALTS_CONSTRUCTOR_ID)?;
        writer.write_i64(0)?;
        writer.write_i32(100)?;
        writer.write_vector_length(1)?;
        writer.write_i32(90)?;
        writer.write_i32(110)?;
        writer.write_i64(7)?;
        Ok(())
    })?;
    let oversized = fixture(|writer| {
        writer.write_u32(FUTURE_SALTS_CONSTRUCTOR_ID)?;
        writer.write_i64(10)?;
        writer.write_i32(100)?;
        writer.write_vector_length(MAX_SERVICE_IDS + 1)?;
        Ok(())
    })?;
    let mut trailing = valid.clone();
    trailing.extend_from_slice(&[0_u8; 4]);
    check_rejections(
        &mut server,
        FUTURE_SALTS_CONSTRUCTOR_ID,
        vec![
            (missing_vector, unexpected_eof),
            (truncated, unexpected_eof),
            (
                boxed_vector,
                ServiceError::Tl(TlError::TooManyVectorElements),
            ),
            (nonpositive, ServiceError::InvalidMessageId),
            (oversized, ServiceError::TooManyIds),
            (trailing, ServiceError::Tl(TlError::TrailingBytes)),
        ],
    )?;
    Ok(())
}
