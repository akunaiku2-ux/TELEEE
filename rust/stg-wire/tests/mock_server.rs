#![forbid(unsafe_code)]

//! Deterministic Sans-I/O mock-server coverage for the existing wire/session
//! composition. These tests use no socket, OS randomness, or live Telegram DC.

use std::vec;

use stg_tl::TlString;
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
use stg_wire::request::RequestError;
use stg_wire::request::RequestKind;
use stg_wire::request::RequestStatus;
use stg_wire::request::RequestTracker;
use stg_wire::response::ResponseDecoder;
use stg_wire::response::ResponseError;
use stg_wire::response::ResponseRegistry;
use stg_wire::rpc::RpcError;
use stg_wire::rpc::encode_rpc_error;
use stg_wire::service::ServiceError;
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
