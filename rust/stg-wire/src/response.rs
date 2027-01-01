#![forbid(unsafe_code)]

//! Bounded RPC response correlation and explicit decoder selection.
//!
//! TL does not carry the expected response type name in an `rpc_result`.
//! This module therefore registers a decoder for each sent request before a
//! response is decoded. Registrations are tied to one session and to the
//! existing [`RequestTracker`]; a response is accepted only when its positive,
//! client-aligned `req_msg_id` has a matching registration.
//!
//! `ResponseDecoder::RpcError` selects the dedicated bounded `rpc_error`
//! codec. `ResponseDecoder::ApplicationObject` selects the existing dynamic
//! application-object gate and explicitly rejects known service constructors,
//! including `rpc_error` and the bare `future_salt` element. Function
//! constructors remain rejected by that gate.
//!
//! A complete `rpc_result` can be decoded directly. `decode_body` is available
//! for a caller that has already delimited a result body and supplies its
//! request ID explicitly; it never guesses a correlation for a bare
//! `rpc_error`. Successful decoding consumes the registration and marks the
//! matching tracked request `Answered`; an RPC error is a valid answered RPC
//! response and remains available as a typed error. `Answered` describes receipt
//! of a valid RPC response, not successful application-handler execution;
//! `Failed` remains for caller-classified pre-response failures. A malformed,
//! mismatched, stale, or wrong-session response leaves both the registration and
//! request lifecycle unchanged. Cancellation, failure, and retry remain explicit
//! caller operations.
//!
//! This module does not recurse through containers/gzip, authenticate a
//! record, perform replay/ACK processing, mutate `SessionOwner`, or perform
//! I/O. Those remain separate integration gates.

extern crate alloc;

use alloc::vec::Vec;
use core::fmt;

use stg_tl::{TlError, TlValue};

use crate::mtproto::{
    MAX_MESSAGE_BODY_BYTES, MESSAGE_CONSTRUCTOR_ID, MtprotoError, decode_rpc_result,
};
use crate::nested::decode_application_object;
use crate::request::{RequestError, RequestStatus, RequestTracker};
use crate::rpc::{RPC_ERROR_CONSTRUCTOR_ID, RpcError, decode_rpc_error};
use crate::service::{CONSTRUCTOR_POLICIES, ServiceError};

/// Hard bound for retained response registrations.
pub const MAX_RESPONSE_REGISTRATIONS: usize = 1_024;

// `future_salt` is a bare element of `future_salts`, not a standalone
// application response. Keep its identity explicit at this boundary.
const FUTURE_SALT_CONSTRUCTOR_ID: u32 = 0x0949_d9dc;

/// The decoder contract registered for one request.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ResponseDecoder {
    RpcError,
    ApplicationObject,
}

/// Registry, correlation, and response-decoding failures.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ResponseError {
    Service(ServiceError),
    Request(RequestError),
    InvalidSession,
    SessionMismatch,
    UnknownRequest(u64),
    UnknownResponse(i64),
    DuplicateRequest(u64),
    TooManyRegistrations,
    AllocationFailed,
    InvalidRequestId,
    InvalidStatusTransition(u64),
    RequestMsgIdMismatch {
        request_id: u64,
        registered_msg_id: i64,
        tracked_msg_id: i64,
    },
    ConstructorMismatch {
        expected: ResponseDecoder,
        actual: u32,
    },
    ServiceConstructor(u32),
}

impl fmt::Display for ResponseError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Service(error) => write!(formatter, "RPC response protocol error: {error}"),
            Self::Request(error) => write!(formatter, "RPC request tracker error: {error}"),
            Self::InvalidSession => {
                formatter.write_str("response registry session ID must be nonzero")
            }
            Self::SessionMismatch => {
                formatter.write_str("response registry and request tracker sessions differ")
            }
            Self::UnknownRequest(request_id) => {
                write!(formatter, "request {request_id} is not tracked")
            }
            Self::UnknownResponse(request_msg_id) => {
                write!(
                    formatter,
                    "no response decoder is registered for req_msg_id {request_msg_id}"
                )
            }
            Self::DuplicateRequest(request_id) => {
                write!(
                    formatter,
                    "request {request_id} or its msg_id is already registered"
                )
            }
            Self::TooManyRegistrations => {
                formatter.write_str("response registration capacity exceeded")
            }
            Self::AllocationFailed => {
                formatter.write_str("response registration allocation failed")
            }
            Self::InvalidRequestId => {
                formatter.write_str("RPC request msg_id must be a positive aligned client ID")
            }
            Self::InvalidStatusTransition(request_id) => {
                write!(formatter, "request {request_id} has not been sent or ACKed")
            }
            Self::RequestMsgIdMismatch {
                request_id,
                registered_msg_id,
                tracked_msg_id,
            } => write!(
                formatter,
                "request {request_id} registration msg_id {registered_msg_id} does not match tracked msg_id {tracked_msg_id}"
            ),
            Self::ConstructorMismatch { expected, actual } => write!(
                formatter,
                "RPC response constructor mismatch: expected {expected:?}, got {actual:#010x}"
            ),
            Self::ServiceConstructor(constructor_id) => write!(
                formatter,
                "service constructor {constructor_id:#010x} is not an application response"
            ),
        }
    }
}

impl From<ServiceError> for ResponseError {
    fn from(error: ServiceError) -> Self {
        Self::Service(error)
    }
}

impl From<RequestError> for ResponseError {
    fn from(error: RequestError) -> Self {
        Self::Request(error)
    }
}

impl From<MtprotoError> for ResponseError {
    fn from(error: MtprotoError) -> Self {
        Self::Service(ServiceError::from(error))
    }
}

impl From<TlError> for ResponseError {
    fn from(error: TlError) -> Self {
        Self::Service(ServiceError::from(error))
    }
}

#[derive(Clone, Copy)]
struct ResponseRegistration {
    request_id: u64,
    request_msg_id: i64,
    decoder: ResponseDecoder,
}

/// A session-scoped, bounded registry of request response decoders.
pub struct ResponseRegistry {
    session_id: i64,
    registrations: Vec<ResponseRegistration>,
}

impl ResponseRegistry {
    /// Crate-private snapshot for atomic session/RPC response composition.
    pub(crate) fn clone_for_rpc_response(&self) -> Self {
        Self {
            session_id: self.session_id,
            registrations: self.registrations.clone(),
        }
    }

    pub fn new(session_id: i64) -> Result<Self, ResponseError> {
        if session_id == 0 {
            return Err(ResponseError::InvalidSession);
        }
        Ok(Self {
            session_id,
            registrations: Vec::new(),
        })
    }

    pub const fn session_id(&self) -> i64 {
        self.session_id
    }

    pub fn len(&self) -> usize {
        self.registrations.len()
    }

    pub fn is_empty(&self) -> bool {
        self.registrations.is_empty()
    }

    /// Registers the decoder for a request that the existing tracker has
    /// already recorded as sent or ACKed. No response decoder is inferred from
    /// the request body or from the incoming constructor. After a retry changes
    /// the tracked msg_id, explicitly unregister the old registration and
    /// register again; decoding an old correlation then fails as stale.
    pub fn register(
        &mut self,
        tracker: &RequestTracker,
        request_id: u64,
        decoder: ResponseDecoder,
    ) -> Result<(), ResponseError> {
        if tracker.session_id() != self.session_id {
            return Err(ResponseError::SessionMismatch);
        }
        let record = tracker
            .get(request_id)
            .ok_or(ResponseError::UnknownRequest(request_id))?;
        if !matches!(record.status(), RequestStatus::Sent | RequestStatus::Acked) {
            return Err(ResponseError::InvalidStatusTransition(request_id));
        }
        let request_msg_id = record.msg_id().ok_or(ResponseError::InvalidRequestId)?;
        validate_request_msg_id(request_msg_id)?;
        if self.registrations.iter().any(|registration| {
            registration.request_id == request_id || registration.request_msg_id == request_msg_id
        }) {
            return Err(ResponseError::DuplicateRequest(request_id));
        }
        if self.registrations.len() >= MAX_RESPONSE_REGISTRATIONS {
            return Err(ResponseError::TooManyRegistrations);
        }
        self.registrations
            .try_reserve(1)
            .map_err(|_| ResponseError::AllocationFailed)?;
        self.registrations.push(ResponseRegistration {
            request_id,
            request_msg_id,
            decoder,
        });
        Ok(())
    }

    /// Explicitly releases a registration after caller-side cancellation or
    /// failure. This does not change the request tracker's status.
    pub fn unregister(&mut self, request_id: u64) -> Result<(), ResponseError> {
        let index = self
            .registrations
            .iter()
            .position(|registration| registration.request_id == request_id)
            .ok_or(ResponseError::UnknownRequest(request_id))?;
        self.registrations.remove(index);
        Ok(())
    }

    /// Decodes one complete `rpc_result` using its `req_msg_id` correlation.
    /// After complete payload validation, the matching tracker request is
    /// marked `Answered` and its registration is consumed. Any earlier error
    /// leaves both unchanged.
    pub fn decode<'a>(
        &mut self,
        tracker: &mut RequestTracker,
        input: &'a [u8],
    ) -> Result<RpcResponse<'a>, ResponseError> {
        if input.len() > MAX_MESSAGE_BODY_BYTES {
            return Err(ServiceError::BodyTooLarge.into());
        }
        let result = decode_rpc_result(input)?;
        self.decode_result(tracker, result.req_msg_id, result.result)
    }

    /// Decodes an already delimited result body with an explicit request ID.
    /// This supports a bare `rpc_error` only when the caller supplies the
    /// correlation; the module does not invent one from the body.
    pub fn decode_body<'a>(
        &mut self,
        tracker: &mut RequestTracker,
        request_msg_id: i64,
        result: &'a [u8],
    ) -> Result<RpcResponse<'a>, ResponseError> {
        self.decode_result(tracker, request_msg_id, result)
    }

    fn decode_result<'a>(
        &mut self,
        tracker: &mut RequestTracker,
        request_msg_id: i64,
        result: &'a [u8],
    ) -> Result<RpcResponse<'a>, ResponseError> {
        validate_request_msg_id(request_msg_id)?;
        let index = self
            .registrations
            .iter()
            .position(|registration| registration.request_msg_id == request_msg_id)
            .ok_or(ResponseError::UnknownResponse(request_msg_id))?;
        let registration = self.registrations[index];
        self.validate_tracker(tracker, registration)?;
        let actual = response_constructor_id(result)?;
        let kind = match registration.decoder {
            ResponseDecoder::RpcError => {
                if actual != RPC_ERROR_CONSTRUCTOR_ID {
                    return Err(ResponseError::ConstructorMismatch {
                        expected: ResponseDecoder::RpcError,
                        actual,
                    });
                }
                RpcResponseKind::Error(decode_rpc_error(result)?)
            }
            ResponseDecoder::ApplicationObject => {
                if is_service_constructor(actual) {
                    return Err(ResponseError::ServiceConstructor(actual));
                }
                RpcResponseKind::Application(decode_application_object(result)?)
            }
        };
        // `mark_answered` validates the status before mutation. Removing an
        // already validated registry index cannot fail, so there is no
        // partially consumed registration after a successful transition.
        tracker.mark_answered(registration.request_id)?;
        Ok(self.finish(index, kind))
    }

    fn validate_tracker(
        &self,
        tracker: &RequestTracker,
        registration: ResponseRegistration,
    ) -> Result<(), ResponseError> {
        if tracker.session_id() != self.session_id {
            return Err(ResponseError::SessionMismatch);
        }
        let record = tracker
            .get(registration.request_id)
            .ok_or(ResponseError::UnknownRequest(registration.request_id))?;
        if !matches!(record.status(), RequestStatus::Sent | RequestStatus::Acked) {
            return Err(ResponseError::InvalidStatusTransition(
                registration.request_id,
            ));
        }
        let tracked_msg_id = record.msg_id().ok_or(ResponseError::InvalidRequestId)?;
        if tracked_msg_id != registration.request_msg_id {
            return Err(ResponseError::RequestMsgIdMismatch {
                request_id: registration.request_id,
                registered_msg_id: registration.request_msg_id,
                tracked_msg_id,
            });
        }
        Ok(())
    }

    fn finish<'a>(&mut self, index: usize, kind: RpcResponseKind<'a>) -> RpcResponse<'a> {
        let registration = self.registrations.remove(index);
        RpcResponse {
            session_id: self.session_id,
            request_id: registration.request_id,
            request_msg_id: registration.request_msg_id,
            kind,
        }
    }
}

impl fmt::Debug for ResponseRegistry {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("ResponseRegistry")
            .field("session_id", &self.session_id)
            .field("registrations", &self.registrations.len())
            .finish()
    }
}

fn validate_request_msg_id(request_msg_id: i64) -> Result<(), ResponseError> {
    if request_msg_id <= 0 || request_msg_id & 3 != 0 || request_msg_id as u32 == 0 {
        return Err(ResponseError::InvalidRequestId);
    }
    Ok(())
}

fn response_constructor_id(body: &[u8]) -> Result<u32, ResponseError> {
    if body.len() > MAX_MESSAGE_BODY_BYTES {
        return Err(ServiceError::BodyTooLarge.into());
    }
    if body.len() < 4 {
        return Err(ServiceError::InvalidBody.into());
    }
    Ok(u32::from_le_bytes([body[0], body[1], body[2], body[3]]))
}

fn is_service_constructor(constructor_id: u32) -> bool {
    constructor_id == RPC_ERROR_CONSTRUCTOR_ID
        || constructor_id == FUTURE_SALT_CONSTRUCTOR_ID
        || constructor_id == MESSAGE_CONSTRUCTOR_ID
        || CONSTRUCTOR_POLICIES
            .iter()
            .any(|entry| entry.constructor_id == constructor_id)
}

/// The explicitly selected response payload.
pub enum RpcResponseKind<'a> {
    Error(RpcError<'a>),
    Application(TlValue<'a>),
}

impl fmt::Debug for RpcResponseKind<'_> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Error(error) => formatter
                .debug_struct("RpcResponseKind")
                .field("variant", &"RpcError")
                .field("error_code", &error.error_code())
                .field("parameter", &error.parameter())
                .finish(),
            Self::Application(_) => formatter.write_str("ApplicationObject"),
        }
    }
}

/// One correlated response. Borrowed values remain tied to the input body.
pub struct RpcResponse<'a> {
    session_id: i64,
    request_id: u64,
    request_msg_id: i64,
    kind: RpcResponseKind<'a>,
}

impl<'a> RpcResponse<'a> {
    pub const fn session_id(&self) -> i64 {
        self.session_id
    }

    pub const fn request_id(&self) -> u64 {
        self.request_id
    }

    pub const fn request_msg_id(&self) -> i64 {
        self.request_msg_id
    }

    pub fn kind(&self) -> &RpcResponseKind<'a> {
        &self.kind
    }

    pub fn into_kind(self) -> RpcResponseKind<'a> {
        self.kind
    }

    pub fn error(&self) -> Option<&RpcError<'a>> {
        match &self.kind {
            RpcResponseKind::Error(error) => Some(error),
            RpcResponseKind::Application(_) => None,
        }
    }

    pub fn application(&self) -> Option<&TlValue<'a>> {
        match &self.kind {
            RpcResponseKind::Application(value) => Some(value),
            RpcResponseKind::Error(_) => None,
        }
    }
}

impl fmt::Debug for RpcResponse<'_> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("RpcResponse")
            .field("session_id", &self.session_id)
            .field("request_id", &self.request_id)
            .field("request_msg_id", &self.request_msg_id)
            .field("kind", &self.kind)
            .finish()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use alloc::vec;
    use alloc::vec::Vec;
    use stg_tl::{TL_VECTOR_CONSTRUCTOR_ID, TlString, Writer, generated_constructor_by_name};

    use crate::mtproto::{RpcResult, encode_rpc_result};
    use crate::request::{RequestKind, RetryDecision};

    fn new_tracker() -> Result<RequestTracker, ResponseError> {
        Ok(RequestTracker::new(42, 3)?)
    }

    fn sent_request(
        tracker: &mut RequestTracker,
        session_id: i64,
        request_id: u64,
        msg_id: i64,
    ) -> Result<(), ResponseError> {
        tracker.enqueue(request_id, session_id, RequestKind::Idempotent, None)?;
        tracker.mark_sent(request_id, session_id, msg_id, 1, None)?;
        Ok(())
    }

    fn application_body() -> Result<Vec<u8>, TlError> {
        let constructor = generated_constructor_by_name("tlsBlockScope")
            .expect("pinned tlsBlockScope constructor");
        let mut writer = Writer::new();
        writer.write_u32(constructor.id)?;
        writer.write_u32(TL_VECTOR_CONSTRUCTOR_ID)?;
        writer.write_vector_length(0)?;
        Ok(writer.into_inner())
    }

    fn error_body() -> Result<Vec<u8>, ResponseError> {
        let error = RpcError::new(429, TlString::from_text("FLOOD_WAIT_17"));
        Ok(crate::rpc::encode_rpc_error(&error)?)
    }

    fn envelope(request_msg_id: i64, result: &[u8]) -> Result<Vec<u8>, ResponseError> {
        Ok(encode_rpc_result(&RpcResult::new(request_msg_id, result))?)
    }

    #[test]
    fn rpc_error_response_is_correlated_consumed_and_redacted() -> Result<(), ResponseError> {
        let mut tracker = new_tracker()?;
        sent_request(&mut tracker, 42, 7, 100)?;
        let mut registry = ResponseRegistry::new(42)?;
        registry.register(&tracker, 7, ResponseDecoder::RpcError)?;
        let body = error_body()?;
        let encoded = envelope(100, &body)?;

        let response = registry.decode(&mut tracker, &encoded)?;
        assert_eq!(response.session_id(), 42);
        assert_eq!(response.request_id(), 7);
        assert_eq!(response.request_msg_id(), 100);
        let error = response.error().expect("RPC error response");
        assert_eq!(error.error_code(), 429);
        assert_eq!(error.parameter(), Some(17));
        assert_eq!(registry.len(), 0);
        assert_eq!(
            tracker.get(7).map(|record| record.status()),
            Some(RequestStatus::Answered)
        );
        let rendered = alloc::format!("{response:?}");
        assert!(!rendered.contains("FLOOD_WAIT_17"));
        assert!(rendered.contains("RpcError"));

        assert!(matches!(
            registry.decode(&mut tracker, &encoded),
            Err(ResponseError::UnknownResponse(100))
        ));
        Ok(())
    }

    #[test]
    fn application_response_uses_the_existing_object_gate() -> Result<(), ResponseError> {
        let mut tracker = new_tracker()?;
        sent_request(&mut tracker, 42, 8, 104)?;
        tracker.mark_acked(8)?;
        let mut registry = ResponseRegistry::new(42)?;
        registry.register(&tracker, 8, ResponseDecoder::ApplicationObject)?;
        let body = application_body()?;
        let encoded = envelope(104, &body)?;

        let response = registry.decode(&mut tracker, &encoded)?;
        assert_eq!(response.request_id(), 8);
        let value = response.application().expect("application response");
        let TlValue::Object(object) = value else {
            panic!("tlsBlockScope must decode as an object");
        };
        assert_eq!(
            object.constructor.id,
            generated_constructor_by_name("tlsBlockScope")
                .expect("pinned constructor")
                .id
        );
        assert!(registry.is_empty());
        assert_eq!(
            tracker.get(8).map(|record| record.status()),
            Some(RequestStatus::Answered)
        );
        Ok(())
    }

    #[test]
    fn bare_error_body_requires_an_explicit_correlation() -> Result<(), ResponseError> {
        let mut tracker = new_tracker()?;
        sent_request(&mut tracker, 42, 9, 108)?;
        let mut registry = ResponseRegistry::new(42)?;
        registry.register(&tracker, 9, ResponseDecoder::RpcError)?;
        let body = error_body()?;

        let response = registry.decode_body(&mut tracker, 108, &body)?;
        assert_eq!(response.request_id(), 9);
        assert_eq!(response.error().expect("RPC error").parameter(), Some(17));
        assert!(registry.is_empty());
        assert_eq!(
            tracker.get(9).map(|record| record.status()),
            Some(RequestStatus::Answered)
        );
        Ok(())
    }

    #[test]
    fn unknown_mismatched_and_malformed_responses_do_not_consume_registration()
    -> Result<(), ResponseError> {
        let mut tracker = new_tracker()?;
        sent_request(&mut tracker, 42, 10, 112)?;
        let mut registry = ResponseRegistry::new(42)?;
        registry.register(&tracker, 10, ResponseDecoder::RpcError)?;
        let application = application_body()?;
        let wrong_type = envelope(112, &application)?;
        let application_id = generated_constructor_by_name("tlsBlockScope")
            .expect("pinned constructor")
            .id;
        assert!(matches!(
            registry.decode(&mut tracker, &wrong_type),
            Err(ResponseError::ConstructorMismatch {
                expected: ResponseDecoder::RpcError,
                actual
            }) if actual == application_id
        ));
        assert_eq!(registry.len(), 1);

        let error = error_body()?;
        let unknown = envelope(116, &error)?;
        assert!(matches!(
            registry.decode(&mut tracker, &unknown),
            Err(ResponseError::UnknownResponse(116))
        ));
        assert_eq!(registry.len(), 1);

        let mut malformed = error;
        malformed.extend_from_slice(&[0; 4]);
        let malformed = envelope(112, &malformed)?;
        assert!(matches!(
            registry.decode(&mut tracker, &malformed),
            Err(ResponseError::Service(ServiceError::Tl(
                TlError::TrailingBytes
            )))
        ));
        assert_eq!(registry.len(), 1);
        assert_eq!(
            tracker.get(10).map(|record| record.status()),
            Some(RequestStatus::Sent)
        );

        let valid = envelope(112, &error_body()?)?;
        assert!(registry.decode(&mut tracker, &valid).is_ok());
        assert!(registry.is_empty());
        assert_eq!(
            tracker.get(10).map(|record| record.status()),
            Some(RequestStatus::Answered)
        );
        Ok(())
    }

    #[test]
    fn application_registration_rejects_service_constructors() -> Result<(), ResponseError> {
        let mut tracker = new_tracker()?;
        sent_request(&mut tracker, 42, 11, 116)?;
        let mut registry = ResponseRegistry::new(42)?;
        registry.register(&tracker, 11, ResponseDecoder::ApplicationObject)?;
        let error = error_body()?;
        let encoded = envelope(116, &error)?;
        assert!(matches!(
            registry.decode(&mut tracker, &encoded),
            Err(ResponseError::ServiceConstructor(RPC_ERROR_CONSTRUCTOR_ID))
        ));
        assert_eq!(registry.len(), 1);

        let future_salt =
            generated_constructor_by_name("future_salt").expect("pinned future_salt constructor");
        let mut bare_element = Vec::new();
        bare_element.extend_from_slice(&future_salt.id.to_le_bytes());
        let encoded = envelope(116, &bare_element)?;
        assert!(matches!(
            registry.decode(&mut tracker, &encoded),
            Err(ResponseError::ServiceConstructor(
                FUTURE_SALT_CONSTRUCTOR_ID
            ))
        ));
        assert_eq!(registry.len(), 1);
        assert_eq!(
            tracker.get(11).map(|record| record.status()),
            Some(RequestStatus::Sent)
        );
        Ok(())
    }

    #[test]
    fn retry_requires_registration_refresh_and_old_response_fails() -> Result<(), ResponseError> {
        let mut tracker = new_tracker()?;
        sent_request(&mut tracker, 42, 12, 120)?;
        let mut registry = ResponseRegistry::new(42)?;
        registry.register(&tracker, 12, ResponseDecoder::RpcError)?;
        assert!(matches!(
            tracker.authorize_retry(12)?,
            RetryDecision::Resend
        ));
        tracker.mark_sent(12, 42, 124, 3, None)?;

        let old_response = envelope(120, &error_body()?)?;
        assert!(matches!(
            registry.decode(&mut tracker, &old_response),
            Err(ResponseError::RequestMsgIdMismatch {
                request_id: 12,
                registered_msg_id: 120,
                tracked_msg_id: 124
            })
        ));
        assert_eq!(registry.len(), 1);
        assert_eq!(
            tracker.get(12).map(|record| record.status()),
            Some(RequestStatus::Sent)
        );

        registry.unregister(12)?;
        registry.register(&tracker, 12, ResponseDecoder::RpcError)?;
        let current_response = envelope(124, &error_body()?)?;
        let response = registry.decode(&mut tracker, &current_response)?;
        assert_eq!(response.request_msg_id(), 124);
        assert!(registry.is_empty());
        assert_eq!(
            tracker.get(12).map(|record| record.status()),
            Some(RequestStatus::Answered)
        );
        Ok(())
    }

    #[test]
    fn oversize_and_terminal_responses_leave_state_unchanged() -> Result<(), ResponseError> {
        let mut tracker = new_tracker()?;
        sent_request(&mut tracker, 42, 13, 128)?;
        let mut registry = ResponseRegistry::new(42)?;
        registry.register(&tracker, 13, ResponseDecoder::ApplicationObject)?;

        let oversized = vec![0; MAX_MESSAGE_BODY_BYTES + 1];
        assert!(matches!(
            registry.decode(&mut tracker, &oversized),
            Err(ResponseError::Service(ServiceError::BodyTooLarge))
        ));
        assert_eq!(registry.len(), 1);
        assert_eq!(
            tracker.get(13).map(|record| record.status()),
            Some(RequestStatus::Sent)
        );

        tracker.mark_cancelled(13)?;
        let response = envelope(128, &application_body()?)?;
        assert!(matches!(
            registry.decode(&mut tracker, &response),
            Err(ResponseError::InvalidStatusTransition(13))
        ));
        assert_eq!(registry.len(), 1);
        registry.unregister(13)?;
        assert!(registry.is_empty());
        Ok(())
    }

    #[test]
    fn registration_capacity_is_bounded_even_with_stale_records() -> Result<(), ResponseError> {
        let mut tracker = RequestTracker::new(42, 1)?;
        let mut registry = ResponseRegistry::new(42)?;
        for index in 0..MAX_RESPONSE_REGISTRATIONS {
            let request_id = index as u64 + 1;
            let msg_id = (index as i64 + 1) * 4;
            sent_request(&mut tracker, 42, request_id, msg_id)?;
            registry.register(&tracker, request_id, ResponseDecoder::RpcError)?;
        }
        assert_eq!(registry.len(), MAX_RESPONSE_REGISTRATIONS);

        // Simulate caller-side terminal cleanup that forgot to unregister.
        // The registry must remain bounded and reject a new registration.
        for index in 0..MAX_RESPONSE_REGISTRATIONS {
            let request_id = index as u64 + 1;
            tracker.mark_answered(request_id)?;
            tracker.purge_terminal(request_id)?;
        }
        let request_id = MAX_RESPONSE_REGISTRATIONS as u64 + 1;
        let msg_id = (MAX_RESPONSE_REGISTRATIONS as i64 + 1) * 4;
        sent_request(&mut tracker, 42, request_id, msg_id)?;
        assert!(matches!(
            registry.register(&tracker, request_id, ResponseDecoder::RpcError),
            Err(ResponseError::TooManyRegistrations)
        ));
        assert_eq!(registry.len(), MAX_RESPONSE_REGISTRATIONS);
        Ok(())
    }

    #[test]
    fn registration_requires_matching_sent_request_and_unique_ids() -> Result<(), ResponseError> {
        assert!(matches!(
            ResponseRegistry::new(0),
            Err(ResponseError::InvalidSession)
        ));
        let mut tracker = new_tracker()?;
        tracker.enqueue(1, 42, RequestKind::Idempotent, None)?;
        let mut registry = ResponseRegistry::new(42)?;
        assert!(matches!(
            registry.register(&tracker, 1, ResponseDecoder::ApplicationObject),
            Err(ResponseError::InvalidStatusTransition(1))
        ));

        tracker.mark_sent(1, 42, 100, 1, None)?;
        registry.register(&tracker, 1, ResponseDecoder::ApplicationObject)?;
        assert!(matches!(
            registry.register(&tracker, 1, ResponseDecoder::RpcError),
            Err(ResponseError::DuplicateRequest(1))
        ));

        let mut other_session = RequestTracker::new(41, 3)?;
        sent_request(&mut other_session, 41, 2, 104)?;
        assert!(matches!(
            registry.register(&other_session, 2, ResponseDecoder::RpcError),
            Err(ResponseError::SessionMismatch)
        ));
        let wrong_session = envelope(100, &error_body()?)?;
        assert!(matches!(
            registry.decode(&mut other_session, &wrong_session),
            Err(ResponseError::SessionMismatch)
        ));
        assert_eq!(registry.len(), 1);
        assert_eq!(
            tracker.get(1).map(|record| record.status()),
            Some(RequestStatus::Sent)
        );

        registry.unregister(1)?;
        assert!(registry.is_empty());
        assert!(matches!(
            registry.unregister(1),
            Err(ResponseError::UnknownRequest(1))
        ));
        Ok(())
    }
}
