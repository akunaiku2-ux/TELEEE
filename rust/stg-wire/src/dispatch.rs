#![forbid(unsafe_code)]

//! Bounded recursive planning and callback dispatch for nested MTProto bodies.
//!
//! The manual codecs in [`crate::mtproto`] delimit `rpc_result`, `msg_copy`,
//! `msg_container`, and `gzip_packed` payloads but deliberately leave their
//! application objects opaque. This module composes those codecs with
//! [`decode_application_object`](crate::nested::decode_application_object) so a
//! caller can validate a complete nested tree before invoking an application
//! handler.
//!
//! Planning is two-phase: every nested application object is decoded and every
//! wrapper is checked before a plan is returned. [`NestedDispatchPlan::dispatch`]
//! then decodes the retained bodies and calls the handler in deterministic
//! order. A malformed later sibling therefore cannot cause an earlier callback.
//! Handler errors are not transactional and are returned to the caller.
//!
//! This is not an authentication, replay, ACK, or session-state layer. The
//! caller must supply metadata from an already verified record and must apply
//! its replay/duplicate policy before dispatch. No socket, key, random source,
//! or `SessionOwner` is owned or mutated here.

extern crate alloc;

use alloc::vec::Vec;
use core::fmt;

use stg_tl::{TlError, TlValue};

use crate::mtproto::{
    GZIP_PACKED_CONSTRUCTOR_ID, MAX_GZIP_DECOMPRESSED_BYTES, MAX_MESSAGE_BODY_BYTES,
    MESSAGE_CONSTRUCTOR_ID, MSG_CONTAINER_CONSTRUCTOR_ID, MSG_COPY_CONSTRUCTOR_ID, Message,
    MessageContainer, MtprotoError, RPC_RESULT_CONSTRUCTOR_ID, decode_gzip_packed,
    decode_message_container, decode_message_copy, decode_rpc_result, decompress_gzip_packed,
    validate_container_message_ids, validate_container_seq_no,
};
use crate::nested::decode_application_object;
use crate::service::{CONSTRUCTOR_POLICIES, ServiceError};

/// Maximum number of wrapper edges traversed while building one plan.
///
/// TL object depth is independently bounded by `decode_application_object`.
pub const MAX_NESTED_DISPATCH_DEPTH: usize = 64;
/// Maximum number of wire bodies visited while building one plan.
pub const MAX_NESTED_DISPATCH_BODIES: usize = 8_192;
/// Aggregate compressed/wire and decompressed bytes visited by one plan.
///
/// This is a conservative local resource bound, not a server configuration.
pub const MAX_NESTED_DISPATCH_BYTES: usize = MAX_GZIP_DECOMPRESSED_BYTES;

/// Authenticated record metadata supplied by the caller for the top-level body.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct NestedDispatchContext {
    pub session_id: i64,
    pub msg_id: i64,
    pub seqno: i32,
}

impl NestedDispatchContext {
    pub fn new(session_id: i64, msg_id: i64, seqno: i32) -> Result<Self, ServiceError> {
        let context = Self {
            session_id,
            msg_id,
            seqno,
        };
        context.validate()?;
        Ok(context)
    }

    fn validate(self) -> Result<(), ServiceError> {
        if self.session_id == 0 {
            return Err(ServiceError::InvalidSession);
        }
        if self.msg_id <= 0 {
            return Err(ServiceError::InvalidMessageId);
        }
        if self.seqno < 0 {
            return Err(ServiceError::InvalidSeqNo);
        }
        Ok(())
    }
}

#[derive(Clone, Copy)]
struct MessageMeta {
    session_id: i64,
    msg_id: i64,
    seqno: i32,
}

impl From<NestedDispatchContext> for MessageMeta {
    fn from(context: NestedDispatchContext) -> Self {
        Self {
            session_id: context.session_id,
            msg_id: context.msg_id,
            seqno: context.seqno,
        }
    }
}

impl MessageMeta {
    fn child(self, message: &Message<'_>) -> Self {
        Self {
            session_id: self.session_id,
            msg_id: message.msg_id,
            seqno: message.seqno,
        }
    }
}

#[derive(Clone, Copy)]
struct WalkPolicy {
    allow_container: bool,
    allow_wrappers: bool,
}

const TOP_LEVEL_POLICY: WalkPolicy = WalkPolicy {
    allow_container: true,
    allow_wrappers: true,
};
const NESTED_POLICY: WalkPolicy = WalkPolicy {
    allow_container: false,
    allow_wrappers: true,
};
const RPC_RESULT_POLICY: WalkPolicy = WalkPolicy {
    allow_container: false,
    allow_wrappers: false,
};

/// One retained, owned application body and its caller-visible metadata.
///
/// The body is private so callers cannot accidentally mutate a plan after its
/// validation pass. Use [`NestedApplicationBody::body`] for read-only access.
#[derive(Clone, Eq, PartialEq)]
pub struct NestedApplicationBody {
    session_id: i64,
    msg_id: i64,
    seqno: i32,
    request_id: Option<i64>,
    depth: usize,
    body: Vec<u8>,
}

impl NestedApplicationBody {
    pub const fn session_id(&self) -> i64 {
        self.session_id
    }

    pub const fn msg_id(&self) -> i64 {
        self.msg_id
    }

    pub const fn seqno(&self) -> i32 {
        self.seqno
    }

    pub const fn request_id(&self) -> Option<i64> {
        self.request_id
    }

    pub const fn depth(&self) -> usize {
        self.depth
    }

    pub fn body(&self) -> &[u8] {
        &self.body
    }
}

impl fmt::Debug for NestedApplicationBody {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("NestedApplicationBody")
            .field("session_id", &self.session_id)
            .field("msg_id", &self.msg_id)
            .field("seqno", &self.seqno)
            .field("request_id", &self.request_id)
            .field("depth", &self.depth)
            .field("body_bytes", &self.body.len())
            .finish()
    }
}

/// A fully validated, owned recursive dispatch plan.
#[derive(Clone, Debug, Default)]
pub struct NestedDispatchPlan {
    messages: Vec<NestedApplicationBody>,
}

impl NestedDispatchPlan {
    pub fn messages(&self) -> &[NestedApplicationBody] {
        &self.messages
    }

    pub fn len(&self) -> usize {
        self.messages.len()
    }

    pub fn is_empty(&self) -> bool {
        self.messages.is_empty()
    }

    /// Dispatches every retained application value in plan order.
    ///
    /// The plan was fully validated by [`plan_nested_dispatch`]. Decoding is
    /// repeated at callback time so returned `TlValue` borrows only the retained
    /// body for the duration of the handler call. A handler error stops later
    /// callbacks; it does not roll back earlier application side effects.
    pub fn dispatch<E, H>(&self, handler: &mut H) -> Result<(), NestedDispatchError<E>>
    where
        H: NestedApplicationHandler<E>,
    {
        for message in &self.messages {
            let value =
                decode_application_object(message.body()).map_err(NestedDispatchError::Protocol)?;
            handler
                .handle(NestedApplication {
                    value,
                    session_id: message.session_id,
                    msg_id: message.msg_id,
                    seqno: message.seqno,
                    request_id: message.request_id,
                    depth: message.depth,
                })
                .map_err(NestedDispatchError::Handler)?;
        }
        Ok(())
    }
}

/// One decoded application value passed to a [`NestedApplicationHandler`].
#[derive(Clone, Debug, PartialEq)]
pub struct NestedApplication<'a> {
    pub value: TlValue<'a>,
    pub session_id: i64,
    pub msg_id: i64,
    pub seqno: i32,
    /// The nearest explicit `rpc_result.req_msg_id`, if one was traversed.
    pub request_id: Option<i64>,
    /// Number of manual wrapper edges traversed to reach this value.
    pub depth: usize,
}

/// Caller-owned application callback.
///
/// The lifetime is generic so a handler cannot retain a borrowed `TlValue`
/// after the callback returns. Implementations may instead copy only the
/// metadata or constructor identity they need.
pub trait NestedApplicationHandler<E> {
    fn handle<'a>(&mut self, application: NestedApplication<'a>) -> Result<(), E>;
}

impl<E, F> NestedApplicationHandler<E> for F
where
    F: for<'a> FnMut(NestedApplication<'a>) -> Result<(), E>,
{
    fn handle<'a>(&mut self, application: NestedApplication<'a>) -> Result<(), E> {
        self(application)
    }
}

/// Protocol/plan failure or an application handler failure.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum NestedDispatchError<E> {
    Protocol(ServiceError),
    Handler(E),
}

impl<E> fmt::Display for NestedDispatchError<E>
where
    E: fmt::Display,
{
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Protocol(error) => write!(formatter, "nested dispatch protocol error: {error}"),
            Self::Handler(error) => write!(formatter, "nested application handler error: {error}"),
        }
    }
}

#[derive(Default)]
struct Budget {
    bodies: usize,
    bytes: usize,
}

impl Budget {
    fn consume_body(&mut self, len: usize) -> Result<(), ServiceError> {
        let bodies = self.bodies.checked_add(1).ok_or(ServiceError::TooManyIds)?;
        if bodies > MAX_NESTED_DISPATCH_BODIES {
            return Err(ServiceError::TooManyIds);
        }
        self.bodies = bodies;
        self.consume_bytes(len)
    }

    fn consume_bytes(&mut self, len: usize) -> Result<(), ServiceError> {
        let bytes = self
            .bytes
            .checked_add(len)
            .ok_or(ServiceError::BodyTooLarge)?;
        if bytes > MAX_NESTED_DISPATCH_BYTES {
            return Err(ServiceError::BodyTooLarge);
        }
        self.bytes = bytes;
        Ok(())
    }
}

fn body_constructor_id(body: &[u8]) -> Result<u32, ServiceError> {
    if body.len() < 4 {
        return Err(ServiceError::InvalidBody);
    }
    Ok(u32::from_le_bytes([body[0], body[1], body[2], body[3]]))
}

fn is_non_application_constructor(id: u32) -> bool {
    id == MESSAGE_CONSTRUCTOR_ID
        || CONSTRUCTOR_POLICIES
            .iter()
            .any(|entry| entry.constructor_id == id)
}

fn copy_body(body: &[u8]) -> Result<Vec<u8>, ServiceError> {
    let mut owned = Vec::new();
    owned
        .try_reserve_exact(body.len())
        .map_err(|_| ServiceError::Tl(TlError::AllocationFailed))?;
    owned.extend_from_slice(body);
    Ok(owned)
}

fn plan_application(
    meta: MessageMeta,
    body: &[u8],
    request_id: Option<i64>,
    depth: usize,
    plan: &mut NestedDispatchPlan,
) -> Result<(), ServiceError> {
    // Validate before retaining the owned copy. No callback has run yet.
    let _ = decode_application_object(body)?;
    let body = copy_body(body)?;
    plan.messages
        .try_reserve(1)
        .map_err(|_| ServiceError::Tl(TlError::AllocationFailed))?;
    plan.messages.push(NestedApplicationBody {
        session_id: meta.session_id,
        msg_id: meta.msg_id,
        seqno: meta.seqno,
        request_id,
        depth,
        body,
    });
    Ok(())
}

fn plan_container(
    meta: MessageMeta,
    container: &MessageContainer<'_>,
    request_id: Option<i64>,
    depth: usize,
    plan: &mut NestedDispatchPlan,
    budget: &mut Budget,
) -> Result<(), ServiceError> {
    validate_container_message_ids(meta.msg_id, container)?;
    validate_container_seq_no(meta.seqno, container)?;
    for message in &container.messages {
        plan_body(
            meta.child(message),
            message.body,
            request_id,
            depth + 1,
            NESTED_POLICY,
            plan,
            budget,
        )?;
    }
    Ok(())
}

#[allow(clippy::too_many_arguments)]
fn plan_body(
    meta: MessageMeta,
    body: &[u8],
    request_id: Option<i64>,
    depth: usize,
    policy: WalkPolicy,
    plan: &mut NestedDispatchPlan,
    budget: &mut Budget,
) -> Result<(), ServiceError> {
    if depth > MAX_NESTED_DISPATCH_DEPTH {
        return Err(ServiceError::Tl(TlError::DepthExceeded));
    }
    if body.len() > MAX_MESSAGE_BODY_BYTES {
        return Err(ServiceError::BodyTooLarge);
    }
    budget.consume_body(body.len())?;
    let id = body_constructor_id(body)?;
    match id {
        RPC_RESULT_CONSTRUCTOR_ID if policy.allow_wrappers => {
            let result = decode_rpc_result(body)?;
            if result.req_msg_id <= 0 {
                return Err(ServiceError::InvalidMessageId);
            }
            if request_id.is_some() {
                // Do not silently replace an outer RPC correlation ID.
                return Err(ServiceError::InvalidConfiguration);
            }
            plan_body(
                meta,
                result.result,
                Some(result.req_msg_id),
                depth + 1,
                RPC_RESULT_POLICY,
                plan,
                budget,
            )?;
        }
        MSG_COPY_CONSTRUCTOR_ID if policy.allow_wrappers => {
            let copy = decode_message_copy(body)?;
            let original = &copy.orig_message;
            plan_body(
                meta.child(original),
                original.body,
                request_id,
                depth + 1,
                NESTED_POLICY,
                plan,
                budget,
            )?;
        }
        MSG_CONTAINER_CONSTRUCTOR_ID => {
            if !policy.allow_container {
                return Err(ServiceError::Protocol(MtprotoError::NestedContainer));
            }
            if !policy.allow_wrappers {
                return Err(ServiceError::UnsupportedConstructor(id));
            }
            let container = decode_message_container(body)?;
            plan_container(meta, &container, request_id, depth, plan, budget)?;
        }
        GZIP_PACKED_CONSTRUCTOR_ID if policy.allow_wrappers => {
            let packed = decode_gzip_packed(body)?;
            let decoded = decompress_gzip_packed(&packed)?;
            // The decompressed container is additional input to the aggregate
            // budget, but is not another wire message count entry.
            budget.consume_bytes(decoded.len())?;
            let container = decode_message_container(&decoded)?;
            plan_container(meta, &container, request_id, depth, plan, budget)?;
        }
        _ if is_non_application_constructor(id) => {
            return Err(ServiceError::UnsupportedConstructor(id));
        }
        _ => plan_application(meta, body, request_id, depth, plan)?,
    }
    Ok(())
}

/// Validates and retains every application object reachable through the four
/// supported manual wrappers.
///
/// The top-level container and gzip payload are allowed to be containers.
/// An `rpc_result` result must be one application `Object`; manual wrappers
/// inside it are rejected rather than guessed. Nested containers hidden by
/// `msg_copy` or an `rpc_result` are rejected, and a nested `rpc_result`
/// cannot overwrite an existing request correlation. All other constructors
/// must pass the existing dynamic application `Object` gate, which rejects
/// unknown and function constructors.
pub fn plan_nested_dispatch(
    context: NestedDispatchContext,
    input: &[u8],
) -> Result<NestedDispatchPlan, ServiceError> {
    context.validate()?;
    let mut plan = NestedDispatchPlan::default();
    let mut budget = Budget::default();
    plan_body(
        MessageMeta::from(context),
        input,
        None,
        0,
        TOP_LEVEL_POLICY,
        &mut plan,
        &mut budget,
    )?;
    Ok(plan)
}

/// Plans and then dispatches one complete nested body.
///
/// Validation of the complete tree finishes before the first callback. Use
/// [`plan_nested_dispatch`] directly when the caller needs to apply its own
/// replay/duplicate policy between planning and dispatch.
pub fn dispatch_application_body<E, H>(
    context: NestedDispatchContext,
    input: &[u8],
    handler: &mut H,
) -> Result<(), NestedDispatchError<E>>
where
    H: NestedApplicationHandler<E>,
{
    let plan = plan_nested_dispatch(context, input).map_err(NestedDispatchError::Protocol)?;
    plan.dispatch(handler)
}

#[cfg(test)]
mod tests {
    use super::*;
    use alloc::vec;
    use stg_tl::{TL_VECTOR_CONSTRUCTOR_ID, Writer, generated_constructor_by_name};

    use crate::mtproto::{
        GzipPacked, MessageCopy, RpcResult, encode_gzip_packed, encode_message_container,
        encode_message_copy, encode_rpc_result,
    };

    fn constructor_id(name: &str) -> u32 {
        generated_constructor_by_name(name)
            .expect("pinned constructor must be generated")
            .id
    }

    fn scope(child: &[u8], count: usize) -> Result<Vec<u8>, TlError> {
        let mut writer = Writer::new();
        writer.write_u32(constructor_id("tlsBlockScope"))?;
        writer.write_u32(TL_VECTOR_CONSTRUCTOR_ID)?;
        writer.write_vector_length(count)?;
        writer.write_raw(child)?;
        Ok(writer.into_inner())
    }

    fn context() -> Result<NestedDispatchContext, ServiceError> {
        NestedDispatchContext::new(42, 100, 4)
    }

    #[derive(Default)]
    struct Collector {
        constructors: Vec<u32>,
        sessions: Vec<i64>,
        msg_ids: Vec<i64>,
        seqnos: Vec<i32>,
        requests: Vec<Option<i64>>,
    }

    impl NestedApplicationHandler<()> for Collector {
        fn handle<'a>(&mut self, application: NestedApplication<'a>) -> Result<(), ()> {
            let NestedApplication {
                value,
                session_id,
                msg_id,
                seqno,
                request_id,
                ..
            } = application;
            let TlValue::Object(object) = value else {
                return Err(());
            };
            self.constructors.push(object.constructor.id);
            self.sessions.push(session_id);
            self.msg_ids.push(msg_id);
            self.seqnos.push(seqno);
            self.requests.push(request_id);
            Ok(())
        }
    }

    struct StopAfterTwo {
        calls: Vec<i64>,
    }

    impl NestedApplicationHandler<&'static str> for StopAfterTwo {
        fn handle<'a>(&mut self, application: NestedApplication<'a>) -> Result<(), &'static str> {
            self.calls.push(application.msg_id);
            if self.calls.len() == 2 {
                Err("stop")
            } else {
                Ok(())
            }
        }
    }

    fn dispatch_collect(
        plan: &NestedDispatchPlan,
        collector: &mut Collector,
    ) -> Result<(), ServiceError> {
        plan.dispatch(collector).map_err(|error| match error {
            NestedDispatchError::Protocol(error) => error,
            NestedDispatchError::Handler(()) => ServiceError::InvalidConfiguration,
        })
    }

    #[test]
    fn application_and_rpc_result_keep_explicit_metadata() -> Result<(), ServiceError> {
        let app = scope(&[], 0)?;
        let plan = plan_nested_dispatch(context()?, &app)?;
        assert_eq!(plan.len(), 1);
        assert_eq!(plan.messages()[0].session_id(), 42);
        assert_eq!(plan.messages()[0].msg_id(), 100);
        assert_eq!(plan.messages()[0].seqno(), 4);
        assert_eq!(plan.messages()[0].request_id(), None);
        assert_eq!(plan.messages()[0].body(), app.as_slice());

        let mut collector = Collector::default();
        dispatch_collect(&plan, &mut collector)?;
        assert_eq!(
            collector.constructors,
            vec![constructor_id("tlsBlockScope")]
        );
        assert_eq!(collector.msg_ids, vec![100]);
        assert_eq!(collector.requests, vec![None]);

        let rpc = encode_rpc_result(&RpcResult::new(77, &app))?;
        let plan = plan_nested_dispatch(context()?, &rpc)?;
        assert_eq!(plan.len(), 1);
        assert_eq!(plan.messages()[0].request_id(), Some(77));
        assert_eq!(plan.messages()[0].msg_id(), 100);
        let mut collector = Collector::default();
        dispatch_collect(&plan, &mut collector)?;
        assert_eq!(collector.requests, vec![Some(77)]);
        Ok(())
    }

    #[test]
    fn container_and_msg_copy_recurse_with_inner_metadata() -> Result<(), ServiceError> {
        let app = scope(&[], 0)?;
        let copy = encode_message_copy(&MessageCopy {
            orig_message: Message::new(20, 2, &app),
        })?;
        let container =
            MessageContainer::new(vec![Message::new(10, 1, &app), Message::new(30, 2, &copy)]);
        let body = encode_message_container(&container)?;
        let plan = plan_nested_dispatch(context()?, &body)?;
        assert_eq!(plan.len(), 2);
        assert_eq!(plan.messages()[0].msg_id(), 10);
        assert_eq!(plan.messages()[0].seqno(), 1);
        assert_eq!(plan.messages()[1].msg_id(), 20);
        assert_eq!(plan.messages()[1].seqno(), 2);
        assert!(
            plan.messages()
                .iter()
                .all(|message| message.body() == app.as_slice())
        );
        Ok(())
    }

    #[test]
    fn gzip_fixture_is_decoded_and_dispatched() -> Result<(), ServiceError> {
        let packed = GzipPacked::new(include_bytes!(
            "../tests/fixtures/dispatch-gzip-container.bin"
        ));
        let decoded = decompress_gzip_packed(&packed)?;
        assert_eq!(
            decoded.as_slice(),
            &include_bytes!("../tests/fixtures/dispatch-gzip-container-plain.bin")[..]
        );
        let body = encode_gzip_packed(&packed)?;
        let plan = plan_nested_dispatch(context()?, &body)?;
        assert_eq!(plan.len(), 1);
        assert_eq!(plan.messages()[0].msg_id(), 10);
        assert_eq!(plan.messages()[0].seqno(), 2);
        assert_eq!(plan.messages()[0].body(), scope(&[], 0)?.as_slice());
        Ok(())
    }

    #[test]
    fn malformed_later_sibling_prevents_every_callback() -> Result<(), ServiceError> {
        let app = scope(&[], 0)?;
        let invalid = [0x11; 4];
        let container = MessageContainer::new(vec![
            Message::new(10, 1, &app),
            Message::new(11, 2, &invalid),
        ]);
        let body = encode_message_container(&container)?;
        let mut collector = Collector::default();
        let result: Result<(), NestedDispatchError<()>> =
            dispatch_application_body(context()?, &body, &mut collector);
        assert!(matches!(result, Err(NestedDispatchError::Protocol(_))));
        assert!(collector.constructors.is_empty());
        Ok(())
    }

    #[test]
    fn nested_containers_and_ambiguous_rpc_results_fail_closed() -> Result<(), ServiceError> {
        let app = scope(&[], 0)?;
        let inner_container =
            encode_message_container(&MessageContainer::new(vec![Message::new(10, 1, &app)]))?;
        let copy = encode_message_copy(&MessageCopy {
            orig_message: Message::new(20, 2, &inner_container),
        })?;
        assert!(matches!(
            plan_nested_dispatch(context()?, &copy),
            Err(ServiceError::Protocol(MtprotoError::NestedContainer))
        ));

        let inner_rpc = encode_rpc_result(&RpcResult::new(2, &app))?;
        let outer_rpc = encode_rpc_result(&RpcResult::new(1, &inner_rpc))?;
        assert!(matches!(
            plan_nested_dispatch(context()?, &outer_rpc),
            Err(ServiceError::UnsupportedConstructor(
                RPC_RESULT_CONSTRUCTOR_ID
            ))
        ));
        Ok(())
    }

    #[test]
    fn rpc_result_does_not_implicitly_unwrap_other_wrappers() -> Result<(), ServiceError> {
        let app = scope(&[], 0)?;
        let copy = encode_message_copy(&MessageCopy {
            orig_message: Message::new(10, 1, &app),
        })?;
        let rpc = encode_rpc_result(&RpcResult::new(1, &copy))?;
        assert!(matches!(
            plan_nested_dispatch(context()?, &rpc),
            Err(ServiceError::UnsupportedConstructor(
                MSG_COPY_CONSTRUCTOR_ID
            ))
        ));
        Ok(())
    }

    #[test]
    fn wrapper_depth_and_aggregate_budgets_are_enforced() -> Result<(), ServiceError> {
        let mut nested = scope(&[], 0)?;
        for _ in 0..(MAX_NESTED_DISPATCH_DEPTH + 1) {
            nested = encode_message_copy(&MessageCopy {
                orig_message: Message::new(10, 1, &nested),
            })?;
        }
        assert!(matches!(
            plan_nested_dispatch(context()?, &nested),
            Err(ServiceError::Tl(TlError::DepthExceeded))
        ));

        let mut budget = Budget::default();
        budget.consume_bytes(MAX_NESTED_DISPATCH_BYTES)?;
        assert_eq!(budget.consume_bytes(1), Err(ServiceError::BodyTooLarge));
        let mut budget = Budget::default();
        for _ in 0..MAX_NESTED_DISPATCH_BODIES {
            budget.consume_body(4)?;
        }
        assert_eq!(budget.consume_body(4), Err(ServiceError::TooManyIds));
        Ok(())
    }

    #[test]
    fn malformed_wrapper_sibling_prevents_every_callback() -> Result<(), ServiceError> {
        let app = scope(&[], 0)?;
        let invalid = [0x11; 4];
        let copy = encode_message_copy(&MessageCopy {
            orig_message: Message::new(20, 2, &invalid),
        })?;
        let container =
            MessageContainer::new(vec![Message::new(10, 1, &app), Message::new(30, 3, &copy)]);
        let body = encode_message_container(&container)?;
        let mut collector = Collector::default();
        let result: Result<(), NestedDispatchError<()>> =
            dispatch_application_body(context()?, &body, &mut collector);
        assert!(matches!(result, Err(NestedDispatchError::Protocol(_))));
        assert!(collector.constructors.is_empty());
        Ok(())
    }

    #[test]
    fn container_rpc_correlation_and_metadata_are_preserved() -> Result<(), ServiceError> {
        let app = scope(&[], 0)?;
        let rpc = encode_rpc_result(&RpcResult::new(77, &app))?;
        let container =
            MessageContainer::new(vec![Message::new(10, 1, &app), Message::new(20, 2, &rpc)]);
        let body = encode_message_container(&container)?;
        let plan = plan_nested_dispatch(context()?, &body)?;
        assert_eq!(plan.len(), 2);
        assert_eq!(plan.messages()[0].msg_id(), 10);
        assert_eq!(plan.messages()[0].seqno(), 1);
        assert_eq!(plan.messages()[0].request_id(), None);
        assert_eq!(plan.messages()[1].msg_id(), 20);
        assert_eq!(plan.messages()[1].seqno(), 2);
        assert_eq!(plan.messages()[1].request_id(), Some(77));

        let mut collector = Collector::default();
        dispatch_collect(&plan, &mut collector)?;
        assert_eq!(collector.msg_ids, vec![10, 20]);
        assert_eq!(collector.seqnos, vec![1, 2]);
        assert_eq!(collector.requests, vec![None, Some(77)]);
        Ok(())
    }

    #[test]
    fn handler_error_stops_later_callbacks_without_rollback() -> Result<(), ServiceError> {
        let app = scope(&[], 0)?;
        let container = MessageContainer::new(vec![
            Message::new(10, 1, &app),
            Message::new(20, 2, &app),
            Message::new(30, 3, &app),
        ]);
        let body = encode_message_container(&container)?;
        let plan = plan_nested_dispatch(context()?, &body)?;
        let mut handler = StopAfterTwo { calls: Vec::new() };
        let result = plan.dispatch(&mut handler);
        assert_eq!(result, Err(NestedDispatchError::Handler("stop")));
        assert_eq!(handler.calls, vec![10, 20]);
        Ok(())
    }

    #[test]
    fn context_and_non_application_service_constructors_are_fail_closed() -> Result<(), ServiceError>
    {
        assert_eq!(
            NestedDispatchContext::new(0, 100, 4).err(),
            Some(ServiceError::InvalidSession)
        );
        assert_eq!(
            NestedDispatchContext::new(42, 0, 4).err(),
            Some(ServiceError::InvalidMessageId)
        );
        assert_eq!(
            NestedDispatchContext::new(42, 100, -1).err(),
            Some(ServiceError::InvalidSeqNo)
        );

        let ack = crate::mtproto::MSGS_ACK_CONSTRUCTOR_ID.to_le_bytes();
        assert!(matches!(
            plan_nested_dispatch(context()?, &ack),
            Err(ServiceError::UnsupportedConstructor(
                crate::mtproto::MSGS_ACK_CONSTRUCTOR_ID
            ))
        ));
        Ok(())
    }
}
