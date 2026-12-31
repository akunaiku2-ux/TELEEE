#![forbid(unsafe_code)]

//! Sans-I/O service-message policy, numbering, ACK, and error state.
//!
//! This module deliberately performs no I/O and does not encrypt records. It
//! contains deterministic inputs and outputs for a later session owner: an
//! injected clock and jitter for `msg_id`, explicit content-relatedness for
//! `seq_no`, bounded ACK batches, and actions for bad-message notifications.
//!
//! Constructor policy is fail-closed. `Unverified` means that the pinned
//! references do not establish one unambiguous rule for this increment; an
//! outgoing allocator refuses that constructor instead of guessing parity.
//! Nested objects and plaintext authorization-key handshake messages are not
//! independent top-level messages. Nested constructor IDs may be listed only
//! for explicit fail-closed policy; they are not dispatched as standalone
//! encrypted messages.

extern crate alloc;

use alloc::vec::Vec;
use core::fmt;

use stg_tl::{Reader, TL_VECTOR_CONSTRUCTOR_ID, TlError, Writer};

use crate::mtproto::{
    GZIP_PACKED_CONSTRUCTOR_ID, MSG_CONTAINER_CONSTRUCTOR_ID, MSG_COPY_CONSTRUCTOR_ID,
    MSGS_ACK_CONSTRUCTOR_ID, MtprotoError, RPC_RESULT_CONSTRUCTOR_ID,
};

pub const BAD_MSG_NOTIFICATION_CONSTRUCTOR_ID: u32 = 0xa7ef_f811;
pub const BAD_SERVER_SALT_CONSTRUCTOR_ID: u32 = 0xedab_447b;
pub const MSGS_STATE_REQ_CONSTRUCTOR_ID: u32 = 0xda69_fb52;
pub const MSGS_STATE_INFO_CONSTRUCTOR_ID: u32 = 0x04de_b57d;
pub const MSGS_ALL_INFO_CONSTRUCTOR_ID: u32 = 0x8cc0_d131;
pub const MSG_DETAILED_INFO_CONSTRUCTOR_ID: u32 = 0x276d_3ec6;
pub const MSG_NEW_DETAILED_INFO_CONSTRUCTOR_ID: u32 = 0x809d_b6df;
pub const MSG_RESEND_REQ_CONSTRUCTOR_ID: u32 = 0x7d86_1a08;
pub const RPC_ANSWER_UNKNOWN_CONSTRUCTOR_ID: u32 = 0x5e2a_d36e;
pub const RPC_ANSWER_DROPPED_RUNNING_CONSTRUCTOR_ID: u32 = 0xcd78_e586;
pub const RPC_ANSWER_DROPPED_CONSTRUCTOR_ID: u32 = 0xa43a_d8b7;
pub const FUTURE_SALTS_CONSTRUCTOR_ID: u32 = 0xae50_0895;
pub const NEW_SESSION_CREATED_CONSTRUCTOR_ID: u32 = 0x9ec2_0908;
pub const DESTROY_SESSION_OK_CONSTRUCTOR_ID: u32 = 0xe220_45fc;
pub const DESTROY_SESSION_NONE_CONSTRUCTOR_ID: u32 = 0x62d3_50c9;
pub const HTTP_WAIT_CONSTRUCTOR_ID: u32 = 0x9299_359f;
pub const RPC_DROP_ANSWER_CONSTRUCTOR_ID: u32 = 0x58e4_a740;
pub const GET_FUTURE_SALTS_CONSTRUCTOR_ID: u32 = 0xb921_bd04;
pub const PING_CONSTRUCTOR_ID: u32 = 0x7abe_77ec;
pub const PING_DELAY_DISCONNECT_CONSTRUCTOR_ID: u32 = 0xf342_7b8c;
pub const PONG_CONSTRUCTOR_ID: u32 = 0x3477_73c5;
pub const DESTROY_SESSION_CONSTRUCTOR_ID: u32 = 0xe751_2126;

/// Protocol service vectors are bounded independently of the TL vector limit.
pub const MAX_SERVICE_IDS: usize = 8_192;
pub const DEFAULT_ACK_BATCH_SIZE: usize = 16;
pub const DEFAULT_ACK_FLUSH_MS: i64 = 2_000;
const NANOS_PER_SECOND: i64 = 1_000_000_000;
const MESSAGE_ID_FRACTION_BITS: u32 = 32;
const MESSAGE_ID_JITTER_BITS: u32 = 22;
const MESSAGE_ID_JITTER_MASK: u32 = (1 << MESSAGE_ID_JITTER_BITS) - 1;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ServiceError {
    Tl(TlError),
    InvalidConstructor { expected: u32, actual: u32 },
    InvalidSeqNo,
    SeqNoOverflow,
    UnsupportedConstructor(u32),
    UnverifiedConstructor(u32),
    AmbiguousSeqNoPolicy(u32),
    InvalidMessageId,
    InvalidSession,
    InvalidTime,
    MessageIdOverflow,
    MessageIdExhausted,
    TooManyIds,
    InvalidConfiguration,
    RetryLimitExceeded,
    UnsupportedBadMessageCode(i32),
    InvalidBody,
    BodyTooLarge,
    Protocol(MtprotoError),
}

impl fmt::Display for ServiceError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Tl(error) => write!(f, "TL error: {error}"),
            Self::InvalidConstructor { expected, actual } => write!(
                f,
                "unexpected service constructor: expected {expected:#010x}, got {actual:#010x}"
            ),
            Self::InvalidSeqNo => f.write_str("invalid service message seq_no"),
            Self::SeqNoOverflow => f.write_str("service seq_no counter overflow"),
            Self::UnsupportedConstructor(id) => write!(f, "unknown service constructor {id:#010x}"),
            Self::UnverifiedConstructor(id) => {
                write!(f, "policy for constructor {id:#010x} is unverified")
            }
            Self::AmbiguousSeqNoPolicy(id) => {
                write!(
                    f,
                    "constructor {id:#010x} requires an explicit seq_no choice"
                )
            }
            Self::InvalidMessageId => f.write_str("service msg_id must be positive"),
            Self::InvalidSession => f.write_str("service session_id must be nonzero"),
            Self::InvalidTime => f.write_str("message time must be a nonnegative Unix timestamp"),
            Self::MessageIdOverflow => f.write_str("message ID timestamp overflow"),
            Self::MessageIdExhausted => {
                f.write_str("message ID space exhausted; start a new session")
            }
            Self::TooManyIds => f.write_str("service vector exceeds 8192 IDs"),
            Self::InvalidConfiguration => f.write_str("invalid service state configuration"),
            Self::RetryLimitExceeded => f.write_str("bounded resend budget exhausted"),
            Self::UnsupportedBadMessageCode(code) => {
                write!(f, "unsupported bad_msg_notification error code {code}")
            }
            Self::InvalidBody => f.write_str("invalid or mismatched service body"),
            Self::BodyTooLarge => f.write_str("service body exceeds its local limit"),
            Self::Protocol(error) => write!(f, "service protocol error: {error}"),
        }
    }
}

impl From<TlError> for ServiceError {
    fn from(error: TlError) -> Self {
        Self::Tl(error)
    }
}

impl From<MtprotoError> for ServiceError {
    fn from(error: MtprotoError) -> Self {
        Self::Protocol(error)
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SeqNoPolicy {
    /// The constructor requires an odd outgoing seq_no and increments the
    /// content-related counter. API-level RPC methods use this policy through
    /// `OutgoingSeqNo::next_api_rpc`.
    ContentRelated,
    /// The constructor requires an even outgoing seq_no and leaves the
    /// content-related counter unchanged.
    NonContentRelated,
    /// The protocol/reference evidence does not select one parity. The caller
    /// must choose explicitly with `OutgoingSeqNo::next_explicit`.
    Either,
    /// No outgoing use is claimed for this constructor in this increment.
    /// It remains a known constructor for incoming parity/ACK validation.
    Unverified,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum IncomingAckPolicy {
    /// Use the received seq_no low bit, as gotd and tdesktop do for ordinary
    /// content-related messages.
    Parity,
    /// The constructor documentation requires an acknowledgment regardless of
    /// the usual parity assumption (for example new_session_created).
    Always,
    /// The constructor documentation explicitly says no acknowledgment is
    /// required for this object itself.
    Never,
    /// Nested/special handling is not safe to infer in this increment.
    Unverified,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ConstructorPolicy {
    pub name: &'static str,
    pub constructor_id: u32,
    pub policy: SeqNoPolicy,
    pub incoming_ack: IncomingAckPolicy,
}

const fn constructor_policy(
    name: &'static str,
    constructor_id: u32,
    policy: SeqNoPolicy,
    incoming_ack: IncomingAckPolicy,
) -> ConstructorPolicy {
    ConstructorPolicy {
        name,
        constructor_id,
        policy,
        incoming_ack,
    }
}

/// Constructor policy for the service objects audited in this increment.
/// Nested IDs are retained for fail-closed validation, not standalone dispatch.
///
/// Each entry has two independent axes. `policy` is the outgoing client
/// policy; `incoming_ack` records the constructor-specific receive/ACK rule.
/// Incoming `Parity` follows gotd and tdesktop's low-bit rule, while `Always`,
/// `Never`, and `Unverified` preserve explicit documentation exceptions or
/// fail closed for nested/special objects. Response/notification constructors
/// are `Unverified` for outgoing use, not unknown constructors. The four
/// wrapper prohibitions and the master prompt's explicit non-content service
/// list are shared with `mtproto::validate_non_content_seq_no` where
/// applicable. The function-section RPCs `rpc_drop_answer`, `get_future_salts`,
/// and `destroy_session` are content-related under the official API-RPC rule.
/// `msg_resend_req` remains an optional service query, so `Either` requires an
/// explicit caller choice. Response/notification constructors without a
/// claimed outgoing owner remain `Unverified`. `Either` and outgoing
/// `Unverified` fail closed in automatic allocation; `Either` has an explicit
/// caller-selection API.
pub const CONSTRUCTOR_POLICIES: &[ConstructorPolicy] = &[
    constructor_policy(
        "rpc_result",
        RPC_RESULT_CONSTRUCTOR_ID,
        SeqNoPolicy::Unverified,
        IncomingAckPolicy::Always,
    ),
    constructor_policy(
        "rpc_answer_unknown",
        RPC_ANSWER_UNKNOWN_CONSTRUCTOR_ID,
        SeqNoPolicy::Unverified,
        IncomingAckPolicy::Unverified,
    ),
    constructor_policy(
        "rpc_answer_dropped_running",
        RPC_ANSWER_DROPPED_RUNNING_CONSTRUCTOR_ID,
        SeqNoPolicy::Unverified,
        IncomingAckPolicy::Unverified,
    ),
    constructor_policy(
        "rpc_answer_dropped",
        RPC_ANSWER_DROPPED_CONSTRUCTOR_ID,
        SeqNoPolicy::Unverified,
        IncomingAckPolicy::Unverified,
    ),
    constructor_policy(
        "new_session_created",
        NEW_SESSION_CREATED_CONSTRUCTOR_ID,
        SeqNoPolicy::Unverified,
        IncomingAckPolicy::Always,
    ),
    constructor_policy(
        "msgs_ack",
        MSGS_ACK_CONSTRUCTOR_ID,
        SeqNoPolicy::NonContentRelated,
        IncomingAckPolicy::Never,
    ),
    constructor_policy(
        "msg_container",
        MSG_CONTAINER_CONSTRUCTOR_ID,
        SeqNoPolicy::NonContentRelated,
        IncomingAckPolicy::Never,
    ),
    constructor_policy(
        "msg_copy",
        MSG_COPY_CONSTRUCTOR_ID,
        SeqNoPolicy::NonContentRelated,
        IncomingAckPolicy::Parity,
    ),
    constructor_policy(
        "gzip_packed",
        GZIP_PACKED_CONSTRUCTOR_ID,
        SeqNoPolicy::NonContentRelated,
        IncomingAckPolicy::Parity,
    ),
    constructor_policy(
        "ping",
        PING_CONSTRUCTOR_ID,
        SeqNoPolicy::NonContentRelated,
        IncomingAckPolicy::Never,
    ),
    constructor_policy(
        "ping_delay_disconnect",
        PING_DELAY_DISCONNECT_CONSTRUCTOR_ID,
        SeqNoPolicy::NonContentRelated,
        IncomingAckPolicy::Never,
    ),
    constructor_policy(
        "pong",
        PONG_CONSTRUCTOR_ID,
        SeqNoPolicy::Unverified,
        IncomingAckPolicy::Never,
    ),
    constructor_policy(
        "http_wait",
        HTTP_WAIT_CONSTRUCTOR_ID,
        SeqNoPolicy::NonContentRelated,
        IncomingAckPolicy::Parity,
    ),
    constructor_policy(
        "msgs_state_req",
        MSGS_STATE_REQ_CONSTRUCTOR_ID,
        SeqNoPolicy::NonContentRelated,
        IncomingAckPolicy::Parity,
    ),
    constructor_policy(
        "msgs_state_info",
        MSGS_STATE_INFO_CONSTRUCTOR_ID,
        SeqNoPolicy::Unverified,
        IncomingAckPolicy::Never,
    ),
    constructor_policy(
        "msgs_all_info",
        MSGS_ALL_INFO_CONSTRUCTOR_ID,
        SeqNoPolicy::Unverified,
        IncomingAckPolicy::Never,
    ),
    constructor_policy(
        "msg_detailed_info",
        MSG_DETAILED_INFO_CONSTRUCTOR_ID,
        SeqNoPolicy::Unverified,
        IncomingAckPolicy::Never,
    ),
    constructor_policy(
        "msg_new_detailed_info",
        MSG_NEW_DETAILED_INFO_CONSTRUCTOR_ID,
        SeqNoPolicy::Unverified,
        IncomingAckPolicy::Never,
    ),
    constructor_policy(
        "future_salts",
        FUTURE_SALTS_CONSTRUCTOR_ID,
        SeqNoPolicy::Unverified,
        IncomingAckPolicy::Never,
    ),
    constructor_policy(
        "bad_msg_notification",
        BAD_MSG_NOTIFICATION_CONSTRUCTOR_ID,
        SeqNoPolicy::Unverified,
        IncomingAckPolicy::Never,
    ),
    constructor_policy(
        "rpc_drop_answer",
        RPC_DROP_ANSWER_CONSTRUCTOR_ID,
        SeqNoPolicy::ContentRelated,
        IncomingAckPolicy::Parity,
    ),
    constructor_policy(
        "get_future_salts",
        GET_FUTURE_SALTS_CONSTRUCTOR_ID,
        SeqNoPolicy::ContentRelated,
        IncomingAckPolicy::Parity,
    ),
    constructor_policy(
        "destroy_session",
        DESTROY_SESSION_CONSTRUCTOR_ID,
        SeqNoPolicy::ContentRelated,
        IncomingAckPolicy::Parity,
    ),
    constructor_policy(
        "destroy_session_ok",
        DESTROY_SESSION_OK_CONSTRUCTOR_ID,
        SeqNoPolicy::Unverified,
        IncomingAckPolicy::Parity,
    ),
    constructor_policy(
        "destroy_session_none",
        DESTROY_SESSION_NONE_CONSTRUCTOR_ID,
        SeqNoPolicy::Unverified,
        IncomingAckPolicy::Parity,
    ),
    constructor_policy(
        "bad_server_salt",
        BAD_SERVER_SALT_CONSTRUCTOR_ID,
        SeqNoPolicy::Unverified,
        IncomingAckPolicy::Never,
    ),
    constructor_policy(
        "msg_resend_req",
        MSG_RESEND_REQ_CONSTRUCTOR_ID,
        SeqNoPolicy::Either,
        IncomingAckPolicy::Parity,
    ),
];

pub fn seq_no_policy(constructor_id: u32) -> Result<SeqNoPolicy, ServiceError> {
    CONSTRUCTOR_POLICIES
        .iter()
        .find(|entry| entry.constructor_id == constructor_id)
        .map(|entry| entry.policy)
        .ok_or(ServiceError::UnsupportedConstructor(constructor_id))
}

/// Validates a caller-supplied outgoing seq_no. `Either` accepts either parity
/// because the caller is making an explicit choice. `Unverified` and unknown
/// constructors fail closed. This function does not perform incoming ACK
/// classification.
pub fn validate_outgoing_seq_no(constructor_id: u32, seqno: i32) -> Result<(), ServiceError> {
    if seqno < 0 {
        return Err(ServiceError::InvalidSeqNo);
    }
    let content_related = seqno & 1 == 1;
    match seq_no_policy(constructor_id)? {
        SeqNoPolicy::ContentRelated if content_related => Ok(()),
        SeqNoPolicy::NonContentRelated if !content_related => Ok(()),
        SeqNoPolicy::Either => Ok(()),
        SeqNoPolicy::ContentRelated | SeqNoPolicy::NonContentRelated => {
            Err(ServiceError::InvalidSeqNo)
        }
        SeqNoPolicy::Unverified => Err(ServiceError::UnverifiedConstructor(constructor_id)),
    }
}

/// Backwards-compatible name for the outgoing service policy check.
pub fn validate_service_seq_no(constructor_id: u32, seqno: i32) -> Result<(), ServiceError> {
    validate_outgoing_seq_no(constructor_id, seqno)
}

/// Validates a received service message and returns whether it needs an ACK.
/// `Parity` uses the received seq_no low bit; `Always` and `Never` implement
/// explicit constructor documentation rules. Outgoing policy is not consulted.
/// Unknown and unsafe nested/special constructors fail closed; ordinary API
/// message constructors are handled by the record layer's own registry.
pub fn validate_incoming_seq_no(constructor_id: u32, seqno: i32) -> Result<bool, ServiceError> {
    if seqno < 0 {
        return Err(ServiceError::InvalidSeqNo);
    }
    let entry = CONSTRUCTOR_POLICIES
        .iter()
        .find(|entry| entry.constructor_id == constructor_id)
        .ok_or(ServiceError::UnsupportedConstructor(constructor_id))?;
    match entry.incoming_ack {
        IncomingAckPolicy::Parity => Ok(crate::mtproto::is_content_related(seqno)),
        IncomingAckPolicy::Always => Ok(true),
        IncomingAckPolicy::Never => Ok(false),
        IncomingAckPolicy::Unverified => Err(ServiceError::UnverifiedConstructor(constructor_id)),
    }
}

/// Allocates outgoing sequence numbers without performing I/O. A failed
/// allocation leaves the counter unchanged. Reset is only for a new session.
#[derive(Clone, Debug, Default)]
pub struct OutgoingSeqNo {
    content_messages: u32,
}

impl OutgoingSeqNo {
    pub const fn new() -> Self {
        Self {
            content_messages: 0,
        }
    }

    /// Allocates with an explicit content-relatedness choice. Non-content
    /// messages reuse the current even value until the next content message,
    /// matching gotd and tdesktop's counter rule.
    pub fn next(&mut self, content_related: bool) -> Result<i32, ServiceError> {
        let doubled = self
            .content_messages
            .checked_mul(2)
            .ok_or(ServiceError::SeqNoOverflow)?;
        let (seqno, next_count) = if content_related {
            (
                doubled.checked_add(1).ok_or(ServiceError::SeqNoOverflow)?,
                self.content_messages
                    .checked_add(1)
                    .ok_or(ServiceError::SeqNoOverflow)?,
            )
        } else {
            (doubled, self.content_messages)
        };
        let seqno = i32::try_from(seqno).map_err(|_| ServiceError::SeqNoOverflow)?;
        self.content_messages = next_count;
        Ok(seqno)
    }

    /// API-level RPC queries must always be content-related. They are not
    /// constructor IDs in this service table, so this method is the explicit
    /// allocation path for them.
    pub fn next_api_rpc(&mut self) -> Result<i32, ServiceError> {
        self.next(true)
    }

    /// Allocates automatically only for a single verified outgoing policy.
    /// `Either` requires `next_explicit`; `Unverified` remains fail-closed.
    pub fn next_for_constructor(&mut self, constructor_id: u32) -> Result<i32, ServiceError> {
        match seq_no_policy(constructor_id)? {
            SeqNoPolicy::ContentRelated => self.next(true),
            SeqNoPolicy::NonContentRelated => self.next(false),
            SeqNoPolicy::Either => Err(ServiceError::AmbiguousSeqNoPolicy(constructor_id)),
            SeqNoPolicy::Unverified => Err(ServiceError::UnverifiedConstructor(constructor_id)),
        }
    }

    /// Allocates after the caller explicitly selects parity for an `Either`
    /// constructor. Mandatory policies still reject the wrong parity, and
    /// `Unverified` constructors cannot be allocated implicitly or explicitly.
    pub fn next_explicit(
        &mut self,
        constructor_id: u32,
        content_related: bool,
    ) -> Result<i32, ServiceError> {
        match seq_no_policy(constructor_id)? {
            SeqNoPolicy::ContentRelated if !content_related => Err(ServiceError::InvalidSeqNo),
            SeqNoPolicy::NonContentRelated if content_related => Err(ServiceError::InvalidSeqNo),
            SeqNoPolicy::ContentRelated | SeqNoPolicy::NonContentRelated | SeqNoPolicy::Either => {
                self.next(content_related)
            }
            SeqNoPolicy::Unverified => Err(ServiceError::UnverifiedConstructor(constructor_id)),
        }
    }

    pub const fn content_message_count(&self) -> u32 {
        self.content_messages
    }

    pub fn reset_for_new_session(&mut self) {
        self.content_messages = 0;
    }
}

/// Deterministic client `msg_id` allocator. The caller supplies Unix nanoseconds
/// and non-secret jitter from its CSPRNG; this module does not generate randomness.
/// IDs are divisible by four, have a nonzero fractional part, and remain
/// monotonic within one session even when the injected clock moves backward.
#[derive(Clone, Debug, Default)]
pub struct MessageIdAllocator {
    last: i64,
}

impl MessageIdAllocator {
    pub const fn new() -> Self {
        Self { last: 0 }
    }

    pub fn next(&mut self, now_unix_nanos: i64, jitter: u32) -> Result<i64, ServiceError> {
        if now_unix_nanos < 0 {
            return Err(ServiceError::InvalidTime);
        }
        let seconds = now_unix_nanos / NANOS_PER_SECOND;
        let nanos = now_unix_nanos % NANOS_PER_SECOND;
        let base = (seconds as u64)
            .checked_mul(1_u64 << MESSAGE_ID_FRACTION_BITS)
            .ok_or(ServiceError::MessageIdOverflow)?;
        let fraction = (((nanos as u64) << MESSAGE_ID_FRACTION_BITS) / NANOS_PER_SECOND as u64)
            ^ u64::from(jitter & MESSAGE_ID_JITTER_MASK);
        let fraction = (fraction & !3) as u32;
        // The protocol asks for a nonzero fractional part. A deterministic
        // smallest nonzero aligned value avoids a zero low word at exact seconds.
        let fraction = if fraction == 0 { 4 } else { fraction };
        let candidate = base | u64::from(fraction);
        let mut candidate =
            i64::try_from(candidate).map_err(|_| ServiceError::MessageIdOverflow)?;

        if candidate <= self.last {
            // Match the reference's bounded fallback: a random multiple of four
            // after the last aligned ID. The jitter is caller-supplied, so tests
            // are deterministic and no CSPRNG is hidden in this no_std module.
            let step = i64::from((jitter >> MESSAGE_ID_JITTER_BITS) & 0x3ff) + 1;
            let increment = step
                .checked_mul(4)
                .ok_or(ServiceError::MessageIdExhausted)?;
            candidate = (self.last & !3)
                .checked_add(increment)
                .ok_or(ServiceError::MessageIdExhausted)?;
            if candidate as u32 == 0 {
                candidate = candidate
                    .checked_add(4)
                    .ok_or(ServiceError::MessageIdExhausted)?;
            }
        }
        if candidate <= self.last || candidate & 3 != 0 || candidate as u32 == 0 {
            return Err(ServiceError::MessageIdExhausted);
        }
        self.last = candidate;
        Ok(candidate)
    }

    pub const fn last(&self) -> i64 {
        self.last
    }

    /// Forgetting the old ID is permitted only after the caller starts a new
    /// server session. It must not be used to bypass monotonicity in one session.
    pub fn reset_for_new_session(&mut self) {
        self.last = 0;
    }
}

fn expect_constructor(reader: &mut Reader<'_>, expected: u32) -> Result<(), ServiceError> {
    let actual = reader.read_u32()?;
    if actual == expected {
        Ok(())
    } else {
        Err(ServiceError::InvalidConstructor { expected, actual })
    }
}

fn validate_ids(ids: &[i64]) -> Result<(), ServiceError> {
    if ids.len() > MAX_SERVICE_IDS {
        return Err(ServiceError::TooManyIds);
    }
    if ids.iter().any(|id| *id <= 0) {
        return Err(ServiceError::InvalidMessageId);
    }
    Ok(())
}

fn encode_id_vector(constructor_id: u32, ids: &[i64]) -> Result<Vec<u8>, ServiceError> {
    validate_ids(ids)?;
    let mut writer = Writer::with_limit(12 + MAX_SERVICE_IDS * 8);
    writer.write_u32(constructor_id)?;
    // These three constructors use Vector<long>, so the boxed vector
    // constructor is present. This differs from msg_container's bare vector.
    writer.write_u32(TL_VECTOR_CONSTRUCTOR_ID)?;
    writer.write_vector_length(ids.len())?;
    for id in ids {
        writer.write_i64(*id)?;
    }
    Ok(writer.into_inner())
}

fn decode_id_vector(input: &[u8], constructor_id: u32) -> Result<Vec<i64>, ServiceError> {
    let mut reader = Reader::new(input);
    expect_constructor(&mut reader, constructor_id)?;
    expect_constructor(&mut reader, TL_VECTOR_CONSTRUCTOR_ID)?;
    let count = reader.read_vector_length()?;
    if count > MAX_SERVICE_IDS {
        return Err(ServiceError::TooManyIds);
    }
    if count > reader.remaining() / 8 {
        return Err(TlError::UnexpectedEof.into());
    }
    let mut ids = Vec::new();
    ids.try_reserve(count)
        .map_err(|_| ServiceError::Tl(TlError::AllocationFailed))?;
    for _ in 0..count {
        let id = reader.read_i64()?;
        if id <= 0 {
            return Err(ServiceError::InvalidMessageId);
        }
        ids.push(id);
    }
    reader.finish()?;
    Ok(ids)
}

/// Encodes `msgs_ack` with the boxed TL vector required by `Vector<long>`.
pub fn encode_msgs_ack(ids: &[i64]) -> Result<Vec<u8>, ServiceError> {
    encode_id_vector(MSGS_ACK_CONSTRUCTOR_ID, ids)
}

pub fn decode_msgs_ack(input: &[u8]) -> Result<Vec<i64>, ServiceError> {
    decode_id_vector(input, MSGS_ACK_CONSTRUCTOR_ID)
}

pub fn encode_msgs_state_req(ids: &[i64]) -> Result<Vec<u8>, ServiceError> {
    encode_id_vector(MSGS_STATE_REQ_CONSTRUCTOR_ID, ids)
}

pub fn decode_msgs_state_req(input: &[u8]) -> Result<Vec<i64>, ServiceError> {
    decode_id_vector(input, MSGS_STATE_REQ_CONSTRUCTOR_ID)
}

pub fn encode_msg_resend_req(ids: &[i64]) -> Result<Vec<u8>, ServiceError> {
    encode_id_vector(MSG_RESEND_REQ_CONSTRUCTOR_ID, ids)
}

pub fn decode_msg_resend_req(input: &[u8]) -> Result<Vec<i64>, ServiceError> {
    decode_id_vector(input, MSG_RESEND_REQ_CONSTRUCTOR_ID)
}

/// A session-scoped ACK queue. A session change discards pending ACKs from the
/// old session, including when the first message in the new session needs no
/// ACK itself. Every returned batch carries its session ID.
#[derive(Clone)]
pub struct AckBatcher {
    session_id: i64,
    pending: Vec<i64>,
    batch_size: usize,
    flush_interval_ms: i64,
    batch_since_ms: i64,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AckBatch {
    pub session_id: i64,
    pub msg_ids: Vec<i64>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AckBatchUpdate {
    pub session_changed: bool,
    pub batch: Option<AckBatch>,
}

impl AckBatcher {
    pub fn new(session_id: i64, now_ms: i64) -> Result<Self, ServiceError> {
        Self::with_config(
            session_id,
            now_ms,
            DEFAULT_ACK_BATCH_SIZE,
            DEFAULT_ACK_FLUSH_MS,
        )
    }

    pub fn with_config(
        session_id: i64,
        now_ms: i64,
        batch_size: usize,
        flush_interval_ms: i64,
    ) -> Result<Self, ServiceError> {
        if session_id == 0
            || batch_size == 0
            || batch_size > MAX_SERVICE_IDS
            || flush_interval_ms <= 0
        {
            return Err(ServiceError::InvalidConfiguration);
        }
        let mut pending = Vec::new();
        pending
            .try_reserve(batch_size)
            .map_err(|_| ServiceError::Tl(TlError::AllocationFailed))?;
        Ok(Self {
            session_id,
            pending,
            batch_size,
            flush_interval_ms,
            batch_since_ms: now_ms,
        })
    }

    /// Queues one received message ID when the caller's ACK decision is true.
    /// The returned batch is ready to send when the configured count is
    /// reached. The caller remains responsible for sending or explicitly
    /// discarding a returned batch.
    fn push_inner(
        &mut self,
        session_id: i64,
        msg_id: i64,
        seqno: i32,
        now_ms: i64,
        acknowledge: bool,
    ) -> Result<AckBatchUpdate, ServiceError> {
        if session_id == 0 {
            return Err(ServiceError::InvalidSession);
        }
        if msg_id <= 0 {
            return Err(ServiceError::InvalidMessageId);
        }
        if seqno < 0 {
            return Err(ServiceError::InvalidSeqNo);
        }
        let session_changed = session_id != self.session_id;
        if session_changed {
            self.pending.clear();
            self.session_id = session_id;
            self.batch_since_ms = now_ms;
        }
        if !acknowledge {
            return Ok(AckBatchUpdate {
                session_changed,
                batch: None,
            });
        }
        if self.pending.contains(&msg_id) {
            return Ok(AckBatchUpdate {
                session_changed,
                batch: None,
            });
        }
        if self.pending.len() >= MAX_SERVICE_IDS {
            return Err(ServiceError::TooManyIds);
        }
        let starts_batch = self.pending.is_empty();
        self.pending
            .try_reserve(1)
            .map_err(|_| ServiceError::Tl(TlError::AllocationFailed))?;
        self.pending.push(msg_id);
        if starts_batch {
            self.batch_since_ms = now_ms;
        }
        let batch = if self.pending.len() >= self.batch_size {
            self.take_batch(now_ms)
        } else {
            None
        };
        Ok(AckBatchUpdate {
            session_changed,
            batch,
        })
    }

    /// Queues an ordinary record-layer message using the received seq_no low
    /// bit, as gotd and tdesktop do. The body/registry must already have been
    /// validated by the caller. Use `push_service` for service constructors
    /// with explicit ACK exceptions.
    pub fn push(
        &mut self,
        session_id: i64,
        msg_id: i64,
        seqno: i32,
        now_ms: i64,
    ) -> Result<AckBatchUpdate, ServiceError> {
        if seqno < 0 {
            return Err(ServiceError::InvalidSeqNo);
        }
        self.push_inner(
            session_id,
            msg_id,
            seqno,
            now_ms,
            crate::mtproto::is_content_related(seqno),
        )
    }

    /// Service-object variant which rejects an unknown constructor before
    /// changing ACK state. Ordinary API messages use `push` after record-layer
    /// constructor validation.
    pub fn push_service(
        &mut self,
        session_id: i64,
        msg_id: i64,
        constructor_id: u32,
        seqno: i32,
        now_ms: i64,
    ) -> Result<AckBatchUpdate, ServiceError> {
        let acknowledge = validate_incoming_seq_no(constructor_id, seqno)?;
        self.push_inner(session_id, msg_id, seqno, now_ms, acknowledge)
    }

    /// Flushes a nonempty queue when the injected clock reaches the configured
    /// interval measured from its first pending ID. Clock regression does not
    /// cause an unsigned time overflow; the count threshold still provides a
    /// bounded flush path.
    pub fn flush_due(&mut self, now_ms: i64) -> Option<AckBatch> {
        if self.pending.is_empty()
            || now_ms.saturating_sub(self.batch_since_ms) < self.flush_interval_ms
        {
            return None;
        }
        self.take_batch(now_ms)
    }

    /// Takes a batch for either standalone `msgs_ack` or piggybacking on an
    /// outgoing container. The batch cannot mix session IDs.
    pub fn take_batch(&mut self, now_ms: i64) -> Option<AckBatch> {
        if self.pending.is_empty() {
            return None;
        }
        let msg_ids = core::mem::take(&mut self.pending);
        self.batch_since_ms = now_ms;
        Some(AckBatch {
            session_id: self.session_id,
            msg_ids,
        })
    }

    pub const fn session_id(&self) -> i64 {
        self.session_id
    }

    pub fn pending_len(&self) -> usize {
        self.pending.len()
    }

    pub fn is_empty(&self) -> bool {
        self.pending.is_empty()
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct BadMsgNotification {
    pub bad_msg_id: i64,
    pub bad_msg_seqno: i32,
    pub error_code: i32,
}

impl BadMsgNotification {
    pub fn new(bad_msg_id: i64, bad_msg_seqno: i32, error_code: i32) -> Result<Self, ServiceError> {
        let notification = Self {
            bad_msg_id,
            bad_msg_seqno,
            error_code,
        };
        notification.validate()?;
        Ok(notification)
    }

    fn validate(&self) -> Result<(), ServiceError> {
        if self.bad_msg_id <= 0 {
            return Err(ServiceError::InvalidMessageId);
        }
        if self.bad_msg_seqno < 0 {
            return Err(ServiceError::InvalidSeqNo);
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct BadServerSalt {
    pub bad_msg_id: i64,
    pub bad_msg_seqno: i32,
    pub error_code: i32,
    pub new_server_salt: i64,
}

impl BadServerSalt {
    pub fn new(
        bad_msg_id: i64,
        bad_msg_seqno: i32,
        error_code: i32,
        new_server_salt: i64,
    ) -> Result<Self, ServiceError> {
        let notification = Self {
            bad_msg_id,
            bad_msg_seqno,
            error_code,
            new_server_salt,
        };
        notification.validate()?;
        Ok(notification)
    }

    fn validate(&self) -> Result<(), ServiceError> {
        if self.bad_msg_id <= 0 {
            return Err(ServiceError::InvalidMessageId);
        }
        if self.bad_msg_seqno < 0 {
            return Err(ServiceError::InvalidSeqNo);
        }
        Ok(())
    }
}

pub fn encode_bad_msg_notification(
    notification: &BadMsgNotification,
) -> Result<Vec<u8>, ServiceError> {
    notification.validate()?;
    let mut writer = Writer::with_limit(32);
    writer.write_u32(BAD_MSG_NOTIFICATION_CONSTRUCTOR_ID)?;
    writer.write_i64(notification.bad_msg_id)?;
    writer.write_i32(notification.bad_msg_seqno)?;
    writer.write_i32(notification.error_code)?;
    Ok(writer.into_inner())
}

pub fn decode_bad_msg_notification(input: &[u8]) -> Result<BadMsgNotification, ServiceError> {
    let mut reader = Reader::new(input);
    expect_constructor(&mut reader, BAD_MSG_NOTIFICATION_CONSTRUCTOR_ID)?;
    let notification =
        BadMsgNotification::new(reader.read_i64()?, reader.read_i32()?, reader.read_i32()?)?;
    reader.finish()?;
    Ok(notification)
}

pub fn encode_bad_server_salt(notification: &BadServerSalt) -> Result<Vec<u8>, ServiceError> {
    notification.validate()?;
    let mut writer = Writer::with_limit(32);
    writer.write_u32(BAD_SERVER_SALT_CONSTRUCTOR_ID)?;
    writer.write_i64(notification.bad_msg_id)?;
    writer.write_i32(notification.bad_msg_seqno)?;
    writer.write_i32(notification.error_code)?;
    writer.write_i64(notification.new_server_salt)?;
    Ok(writer.into_inner())
}

pub fn decode_bad_server_salt(input: &[u8]) -> Result<BadServerSalt, ServiceError> {
    let mut reader = Reader::new(input);
    expect_constructor(&mut reader, BAD_SERVER_SALT_CONSTRUCTOR_ID)?;
    let notification = BadServerSalt::new(
        reader.read_i64()?,
        reader.read_i32()?,
        reader.read_i32()?,
        reader.read_i64()?,
    )?;
    reader.finish()?;
    Ok(notification)
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum BadMessageAction {
    /// Synchronize the clock and resend with a corrected msg_id/container.
    /// Code 16 is the time-correction case; the caller still owns any resend.
    SynchronizeTimeAndResend,
    /// Emit a redacted bug diagnostic and reset the session. The session owner
    /// must reconcile pending requests; this module does not perform the reset.
    ResetSession,
    Resend,
    /// Replace the connection/session after caller reconciliation. This is
    /// used for seq_no errors that require a new session ID.
    NewSession,
    /// Code 17 requires both clock correction from the notification's own
    /// server `msg_id` and replacement of the old session/connection. It must
    /// not be answered by reusing the old session's monotonic ID/seq_no state.
    SynchronizeTimeAndNewSession,
    /// A bad_msg_notification has no salt field. The caller must obtain the
    /// replacement salt through bad_server_salt before resending.
    UpdateSaltRequired,
    /// Split the original container and resend once. The caller supplies the
    /// original container and must consume a one-attempt budget.
    SplitContainerAndResendOnce,
}

/// Maps every code required by the G1 master prompt without performing I/O.
pub fn plan_bad_message(
    notification: &BadMsgNotification,
) -> Result<BadMessageAction, ServiceError> {
    notification.validate()?;
    match notification.error_code {
        16 => Ok(BadMessageAction::SynchronizeTimeAndResend),
        // The master prompt requires clock synchronization for code 17, and
        // gotd additionally fails the old session. Preserve both requirements:
        // reset from the notification's own server msg_id, then replace the
        // session/connection rather than resending with old monotonic state.
        17 => Ok(BadMessageAction::SynchronizeTimeAndNewSession),
        18 | 19 | 34 | 35 => Ok(BadMessageAction::ResetSession),
        20 => Ok(BadMessageAction::Resend),
        32 | 33 => Ok(BadMessageAction::NewSession),
        48 => Ok(BadMessageAction::UpdateSaltRequired),
        64 => Ok(BadMessageAction::SplitContainerAndResendOnce),
        code => Err(ServiceError::UnsupportedBadMessageCode(code)),
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum BadServerSaltAction {
    /// The notification refers to a recently sent message. The session owner
    /// must update the salt and enqueue a bounded resend with a fresh msg_id.
    UpdateSaltAndResend(i64),
    /// The notification does not refer to a recently sent message. Do not
    /// resend or apply an unsolicited salt from this notification.
    Ignore,
}

/// Plans a bad_server_salt notification without performing I/O. The caller
/// must supply the result of its recent-send lookup. The official rule and
/// tdesktop's `wasSent` check require that match before applying the salt/time
/// correction and resending. Without a match, ignoring the notification avoids
/// a replay-driven salt change. gotd instead stores the salt unconditionally;
/// this project deliberately does not copy that reference divergence.
pub fn plan_bad_server_salt(
    notification: &BadServerSalt,
    was_sent_recently: bool,
) -> Result<BadServerSaltAction, ServiceError> {
    notification.validate()?;
    if notification.error_code != 48 {
        return Err(ServiceError::UnsupportedBadMessageCode(
            notification.error_code,
        ));
    }
    if was_sent_recently {
        Ok(BadServerSaltAction::UpdateSaltAndResend(
            notification.new_server_salt,
        ))
    } else {
        Ok(BadServerSaltAction::Ignore)
    }
}

/// A caller-owned bound for resends. Keep one budget for the lifetime of the
/// request it protects; code 64 must use a budget of one.
pub struct ResendBudget {
    remaining: u8,
}

impl ResendBudget {
    /// Builds the conservative one-attempt budget for an action that resends.
    /// Code 64 therefore cannot be retried indefinitely. Reset/new-session
    /// actions are rejected here because their session owner must reconcile
    /// pending requests before any resend is planned.
    pub fn for_bad_message(notification: &BadMsgNotification) -> Result<Self, ServiceError> {
        match plan_bad_message(notification)? {
            BadMessageAction::SynchronizeTimeAndResend
            | BadMessageAction::Resend
            | BadMessageAction::UpdateSaltRequired
            | BadMessageAction::SplitContainerAndResendOnce => Self::new(1),
            BadMessageAction::ResetSession
            | BadMessageAction::NewSession
            | BadMessageAction::SynchronizeTimeAndNewSession => {
                Err(ServiceError::InvalidConfiguration)
            }
        }
    }

    /// Constructs a caller-reviewed budget for a later session policy. Code 64
    /// callers must use `for_bad_message` (or an explicit budget of one).
    pub fn new(max_attempts: u8) -> Result<Self, ServiceError> {
        if max_attempts == 0 {
            return Err(ServiceError::InvalidConfiguration);
        }
        Ok(Self {
            remaining: max_attempts,
        })
    }

    pub fn consume(&mut self) -> Result<(), ServiceError> {
        if self.remaining == 0 {
            return Err(ServiceError::RetryLimitExceeded);
        }
        self.remaining -= 1;
        Ok(())
    }

    pub const fn remaining(&self) -> u8 {
        self.remaining
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use alloc::vec;

    #[test]
    fn policy_table_is_unique_and_separates_outgoing_from_incoming() {
        for (index, entry) in CONSTRUCTOR_POLICIES.iter().enumerate() {
            assert!(!entry.name.is_empty());
            assert!(
                CONSTRUCTOR_POLICIES[..index]
                    .iter()
                    .all(|previous| previous.constructor_id != entry.constructor_id)
            );
            assert_eq!(seq_no_policy(entry.constructor_id), Ok(entry.policy));
            let mut numbers = OutgoingSeqNo::new();
            match entry.policy {
                SeqNoPolicy::ContentRelated => {
                    assert!(validate_outgoing_seq_no(entry.constructor_id, 1).is_ok());
                    assert_eq!(
                        validate_outgoing_seq_no(entry.constructor_id, 2),
                        Err(ServiceError::InvalidSeqNo)
                    );
                    assert_eq!(numbers.next_for_constructor(entry.constructor_id), Ok(1));
                    assert_eq!(numbers.content_message_count(), 1);
                }
                SeqNoPolicy::NonContentRelated => {
                    assert!(validate_outgoing_seq_no(entry.constructor_id, 2).is_ok());
                    assert_eq!(
                        validate_outgoing_seq_no(entry.constructor_id, 1),
                        Err(ServiceError::InvalidSeqNo)
                    );
                    // A fresh non-content allocator reuses the initial even zero.
                    assert_eq!(numbers.next_for_constructor(entry.constructor_id), Ok(0));
                    assert_eq!(numbers.content_message_count(), 0);
                }
                SeqNoPolicy::Either => {
                    assert!(validate_outgoing_seq_no(entry.constructor_id, 1).is_ok());
                    assert!(validate_outgoing_seq_no(entry.constructor_id, 2).is_ok());
                    assert_eq!(
                        numbers.next_for_constructor(entry.constructor_id),
                        Err(ServiceError::AmbiguousSeqNoPolicy(entry.constructor_id))
                    );
                    assert_eq!(numbers.content_message_count(), 0);
                    assert_eq!(numbers.next_explicit(entry.constructor_id, true), Ok(1));
                    assert_eq!(numbers.next_explicit(entry.constructor_id, false), Ok(2));
                }
                SeqNoPolicy::Unverified => {
                    assert_eq!(
                        validate_outgoing_seq_no(entry.constructor_id, 2),
                        Err(ServiceError::UnverifiedConstructor(entry.constructor_id))
                    );
                    assert_eq!(
                        numbers.next_for_constructor(entry.constructor_id),
                        Err(ServiceError::UnverifiedConstructor(entry.constructor_id))
                    );
                    assert_eq!(
                        numbers.next_explicit(entry.constructor_id, true),
                        Err(ServiceError::UnverifiedConstructor(entry.constructor_id))
                    );
                    assert_eq!(numbers.content_message_count(), 0);
                }
            }
            match entry.incoming_ack {
                IncomingAckPolicy::Parity => {
                    assert_eq!(validate_incoming_seq_no(entry.constructor_id, 1), Ok(true));
                    assert_eq!(validate_incoming_seq_no(entry.constructor_id, 2), Ok(false));
                }
                IncomingAckPolicy::Always => {
                    assert_eq!(validate_incoming_seq_no(entry.constructor_id, 1), Ok(true));
                    assert_eq!(validate_incoming_seq_no(entry.constructor_id, 2), Ok(true));
                }
                IncomingAckPolicy::Never => {
                    assert_eq!(validate_incoming_seq_no(entry.constructor_id, 1), Ok(false));
                    assert_eq!(validate_incoming_seq_no(entry.constructor_id, 2), Ok(false));
                }
                IncomingAckPolicy::Unverified => {
                    assert_eq!(
                        validate_incoming_seq_no(entry.constructor_id, 1),
                        Err(ServiceError::UnverifiedConstructor(entry.constructor_id))
                    );
                }
            }
        }
        assert_eq!(
            seq_no_policy(0x1234_5678),
            Err(ServiceError::UnsupportedConstructor(0x1234_5678))
        );
        assert_eq!(
            validate_incoming_seq_no(0x1234_5678, 2),
            Err(ServiceError::UnsupportedConstructor(0x1234_5678))
        );
        assert_eq!(
            validate_outgoing_seq_no(PING_CONSTRUCTOR_ID, -1),
            Err(ServiceError::InvalidSeqNo)
        );
        assert_eq!(
            validate_incoming_seq_no(PING_CONSTRUCTOR_ID, -1),
            Err(ServiceError::InvalidSeqNo)
        );
    }

    #[test]
    fn policy_table_matches_reviewed_classification() {
        let expected = [
            (
                "rpc_result",
                RPC_RESULT_CONSTRUCTOR_ID,
                SeqNoPolicy::Unverified,
                IncomingAckPolicy::Always,
            ),
            (
                "rpc_answer_unknown",
                RPC_ANSWER_UNKNOWN_CONSTRUCTOR_ID,
                SeqNoPolicy::Unverified,
                IncomingAckPolicy::Unverified,
            ),
            (
                "rpc_answer_dropped_running",
                RPC_ANSWER_DROPPED_RUNNING_CONSTRUCTOR_ID,
                SeqNoPolicy::Unverified,
                IncomingAckPolicy::Unverified,
            ),
            (
                "rpc_answer_dropped",
                RPC_ANSWER_DROPPED_CONSTRUCTOR_ID,
                SeqNoPolicy::Unverified,
                IncomingAckPolicy::Unverified,
            ),
            (
                "new_session_created",
                NEW_SESSION_CREATED_CONSTRUCTOR_ID,
                SeqNoPolicy::Unverified,
                IncomingAckPolicy::Always,
            ),
            (
                "msgs_ack",
                MSGS_ACK_CONSTRUCTOR_ID,
                SeqNoPolicy::NonContentRelated,
                IncomingAckPolicy::Never,
            ),
            (
                "msg_container",
                MSG_CONTAINER_CONSTRUCTOR_ID,
                SeqNoPolicy::NonContentRelated,
                IncomingAckPolicy::Never,
            ),
            (
                "msg_copy",
                MSG_COPY_CONSTRUCTOR_ID,
                SeqNoPolicy::NonContentRelated,
                IncomingAckPolicy::Parity,
            ),
            (
                "gzip_packed",
                GZIP_PACKED_CONSTRUCTOR_ID,
                SeqNoPolicy::NonContentRelated,
                IncomingAckPolicy::Parity,
            ),
            (
                "ping",
                PING_CONSTRUCTOR_ID,
                SeqNoPolicy::NonContentRelated,
                IncomingAckPolicy::Never,
            ),
            (
                "ping_delay_disconnect",
                PING_DELAY_DISCONNECT_CONSTRUCTOR_ID,
                SeqNoPolicy::NonContentRelated,
                IncomingAckPolicy::Never,
            ),
            (
                "pong",
                PONG_CONSTRUCTOR_ID,
                SeqNoPolicy::Unverified,
                IncomingAckPolicy::Never,
            ),
            (
                "http_wait",
                HTTP_WAIT_CONSTRUCTOR_ID,
                SeqNoPolicy::NonContentRelated,
                IncomingAckPolicy::Parity,
            ),
            (
                "msgs_state_req",
                MSGS_STATE_REQ_CONSTRUCTOR_ID,
                SeqNoPolicy::NonContentRelated,
                IncomingAckPolicy::Parity,
            ),
            (
                "msgs_state_info",
                MSGS_STATE_INFO_CONSTRUCTOR_ID,
                SeqNoPolicy::Unverified,
                IncomingAckPolicy::Never,
            ),
            (
                "msgs_all_info",
                MSGS_ALL_INFO_CONSTRUCTOR_ID,
                SeqNoPolicy::Unverified,
                IncomingAckPolicy::Never,
            ),
            (
                "msg_detailed_info",
                MSG_DETAILED_INFO_CONSTRUCTOR_ID,
                SeqNoPolicy::Unverified,
                IncomingAckPolicy::Never,
            ),
            (
                "msg_new_detailed_info",
                MSG_NEW_DETAILED_INFO_CONSTRUCTOR_ID,
                SeqNoPolicy::Unverified,
                IncomingAckPolicy::Never,
            ),
            (
                "future_salts",
                FUTURE_SALTS_CONSTRUCTOR_ID,
                SeqNoPolicy::Unverified,
                IncomingAckPolicy::Never,
            ),
            (
                "bad_msg_notification",
                BAD_MSG_NOTIFICATION_CONSTRUCTOR_ID,
                SeqNoPolicy::Unverified,
                IncomingAckPolicy::Never,
            ),
            (
                "rpc_drop_answer",
                RPC_DROP_ANSWER_CONSTRUCTOR_ID,
                SeqNoPolicy::ContentRelated,
                IncomingAckPolicy::Parity,
            ),
            (
                "get_future_salts",
                GET_FUTURE_SALTS_CONSTRUCTOR_ID,
                SeqNoPolicy::ContentRelated,
                IncomingAckPolicy::Parity,
            ),
            (
                "destroy_session",
                DESTROY_SESSION_CONSTRUCTOR_ID,
                SeqNoPolicy::ContentRelated,
                IncomingAckPolicy::Parity,
            ),
            (
                "destroy_session_ok",
                DESTROY_SESSION_OK_CONSTRUCTOR_ID,
                SeqNoPolicy::Unverified,
                IncomingAckPolicy::Parity,
            ),
            (
                "destroy_session_none",
                DESTROY_SESSION_NONE_CONSTRUCTOR_ID,
                SeqNoPolicy::Unverified,
                IncomingAckPolicy::Parity,
            ),
            (
                "bad_server_salt",
                BAD_SERVER_SALT_CONSTRUCTOR_ID,
                SeqNoPolicy::Unverified,
                IncomingAckPolicy::Never,
            ),
            (
                "msg_resend_req",
                MSG_RESEND_REQ_CONSTRUCTOR_ID,
                SeqNoPolicy::Either,
                IncomingAckPolicy::Parity,
            ),
        ];
        assert_eq!(expected.len(), CONSTRUCTOR_POLICIES.len());
        for (name, constructor_id, policy, incoming_ack) in expected {
            let entry = CONSTRUCTOR_POLICIES
                .iter()
                .find(|entry| entry.constructor_id == constructor_id)
                .unwrap_or_else(|| panic!("missing reviewed constructor {name}"));
            assert_eq!(entry.name, name);
            assert_eq!(entry.policy, policy, "{}", entry.name);
            assert_eq!(entry.incoming_ack, incoming_ack, "{}", entry.name);
        }
    }

    #[test]
    fn explicit_four_constructor_rules_agree_with_record_layer()
    -> Result<(), crate::mtproto::MtprotoError> {
        for constructor in [
            MSGS_ACK_CONSTRUCTOR_ID,
            MSG_CONTAINER_CONSTRUCTOR_ID,
            MSG_COPY_CONSTRUCTOR_ID,
            GZIP_PACKED_CONSTRUCTOR_ID,
        ] {
            assert_eq!(
                seq_no_policy(constructor),
                Ok(SeqNoPolicy::NonContentRelated)
            );
            crate::mtproto::validate_non_content_seq_no(constructor, 2)?;
            assert!(validate_outgoing_seq_no(constructor, 2).is_ok());
            assert!(validate_outgoing_seq_no(constructor, 1).is_err());
        }
        Ok(())
    }

    #[test]
    fn official_rpc_and_copy_policies_are_explicit() -> Result<(), ServiceError> {
        for constructor in [
            RPC_DROP_ANSWER_CONSTRUCTOR_ID,
            GET_FUTURE_SALTS_CONSTRUCTOR_ID,
            DESTROY_SESSION_CONSTRUCTOR_ID,
        ] {
            assert_eq!(seq_no_policy(constructor), Ok(SeqNoPolicy::ContentRelated));
            assert!(validate_outgoing_seq_no(constructor, 1).is_ok());
            assert_eq!(
                validate_outgoing_seq_no(constructor, 2),
                Err(ServiceError::InvalidSeqNo)
            );
        }
        assert_eq!(
            seq_no_policy(MSG_RESEND_REQ_CONSTRUCTOR_ID),
            Ok(SeqNoPolicy::Either)
        );
        assert_eq!(
            seq_no_policy(MSG_COPY_CONSTRUCTOR_ID),
            Ok(SeqNoPolicy::NonContentRelated)
        );
        assert!(validate_incoming_seq_no(MSG_COPY_CONSTRUCTOR_ID, 1)?);
        assert!(!validate_incoming_seq_no(MSG_COPY_CONSTRUCTOR_ID, 2)?);
        Ok(())
    }

    #[test]
    fn outgoing_seq_no_allocates_content_service_and_explicit_choices() -> Result<(), ServiceError>
    {
        let mut numbers = OutgoingSeqNo::new();
        assert_eq!(numbers.next(true)?, 1);
        assert_eq!(numbers.next(false)?, 2);
        assert_eq!(numbers.next(false)?, 2);
        assert_eq!(numbers.next(true)?, 3);
        assert_eq!(numbers.next(false)?, 4);
        assert_eq!(numbers.content_message_count(), 2);
        assert_eq!(numbers.next_for_constructor(PING_CONSTRUCTOR_ID)?, 4);

        for (constructor, expected) in [
            (RPC_DROP_ANSWER_CONSTRUCTOR_ID, 5),
            (GET_FUTURE_SALTS_CONSTRUCTOR_ID, 7),
            (DESTROY_SESSION_CONSTRUCTOR_ID, 9),
        ] {
            assert_eq!(numbers.next_for_constructor(constructor)?, expected);
        }
        assert_eq!(numbers.content_message_count(), 5);
        assert_eq!(
            numbers.next_explicit(GET_FUTURE_SALTS_CONSTRUCTOR_ID, false),
            Err(ServiceError::InvalidSeqNo)
        );
        assert_eq!(numbers.content_message_count(), 5);

        assert_eq!(
            numbers.next_for_constructor(MSG_RESEND_REQ_CONSTRUCTOR_ID),
            Err(ServiceError::AmbiguousSeqNoPolicy(
                MSG_RESEND_REQ_CONSTRUCTOR_ID
            ))
        );
        assert_eq!(numbers.content_message_count(), 5);
        assert_eq!(
            numbers.next_explicit(MSG_RESEND_REQ_CONSTRUCTOR_ID, true)?,
            11
        );
        assert_eq!(
            numbers.next_explicit(MSG_RESEND_REQ_CONSTRUCTOR_ID, false)?,
            12
        );
        assert_eq!(numbers.next_api_rpc()?, 13);
        assert_eq!(numbers.content_message_count(), 7);
        assert_eq!(
            numbers.next_for_constructor(RPC_RESULT_CONSTRUCTOR_ID),
            Err(ServiceError::UnverifiedConstructor(
                RPC_RESULT_CONSTRUCTOR_ID
            ))
        );
        assert_eq!(
            numbers.next_explicit(PING_CONSTRUCTOR_ID, true),
            Err(ServiceError::InvalidSeqNo)
        );
        numbers.reset_for_new_session();
        assert_eq!(numbers.next_api_rpc()?, 1);
        Ok(())
    }

    #[test]
    fn outgoing_seq_no_overflow_does_not_mutate_state() {
        let mut numbers = OutgoingSeqNo::new();
        numbers.content_messages = 1_073_741_823;
        assert_eq!(numbers.next(true), Ok(i32::MAX));
        assert_eq!(numbers.content_message_count(), 1_073_741_824);
        assert_eq!(numbers.next(false), Err(ServiceError::SeqNoOverflow));
        assert_eq!(numbers.content_message_count(), 1_073_741_824);
    }

    #[test]
    fn message_ids_match_vectors_and_remain_monotonic_on_clock_regression()
    -> Result<(), ServiceError> {
        let mut ids = MessageIdAllocator::new();
        // Independent gotd-style time/fraction vectors, with the client yield
        // bits zero and the protocol's nonzero low-word fallback.
        let first = ids.next(1_700_000_000_123_456_789, 0x0012_3456)?;
        let second = ids.next(1_700_000_000_123_456_789, 0x0012_3456)?;
        let after_clock_regression = ids.next(1_699_999_999_000_000_000, 0x0012_3456)?;
        assert_eq!(first, 0x6553_f100_1f88_e960);
        assert_eq!(second, 0x6553_f100_1f88_e964);
        assert_eq!(after_clock_regression, 0x6553_f100_1f88_e968);
        for id in [first, second, after_clock_regression] {
            assert_eq!(id & 3, 0);
            assert_ne!(id & 0xffff_ffff, 0);
        }
        assert_eq!(ids.last(), after_clock_regression);
        ids.reset_for_new_session();
        assert_eq!(ids.last(), 0);
        assert_eq!(
            ids.next(1_700_000_000_000_000_000, 0)?,
            0x6553_f100_0000_0004
        );
        assert_eq!(
            ids.next(1_700_000_000_000_000_000, 0)?,
            0x6553_f100_0000_0008
        );
        // High jitter bits select a larger bounded fallback step.
        ids.reset_for_new_session();
        assert_eq!(
            ids.next(1_700_000_000_000_000_000, 0x0040_0000)?,
            0x6553_f100_0000_0004
        );
        assert_eq!(
            ids.next(1_700_000_000_000_000_000, 0x0040_0000)?,
            0x6553_f100_0000_000c
        );
        Ok(())
    }

    #[test]
    fn message_id_fallback_never_emits_zero_low_word() -> Result<(), ServiceError> {
        let mut ids = MessageIdAllocator::new();
        let now = 1_700_000_000_999_999_999;
        let first = ids.next(now, 0)?;
        assert_eq!(first, 0x6553_f100_ffff_fff8);
        let second = ids.next(now, 0)?;
        assert_eq!(second, 0x6553_f100_ffff_fffc);

        // The next aligned fallback crosses into the next second with a zero
        // low word. The official nonzero-fraction rule requires one more step
        // of four, even though the pinned gotd fallback does not add that guard.
        let third = ids.next(now, 0)?;
        assert_eq!(third, 0x6553_f101_0000_0004);
        assert_eq!(third & 3, 0);
        assert_ne!(third as u32, 0);
        Ok(())
    }

    #[test]
    fn message_id_matches_the_pinned_gotd_client_vector() -> Result<(), ServiceError> {
        let mut ids = MessageIdAllocator::new();
        // gotd proto/message_id_test.go: 2018-10-10 23:42:06.000013600 UTC.
        let id = ids.next(1_539_214_926_000_013_600, 0)?;
        assert_eq!(id, 0x5bbe_8e4e_0000_e428);
        assert_eq!(id & 3, 0);
        assert_ne!(id & 0xffff_ffff, 0);
        Ok(())
    }

    #[test]
    fn message_id_errors_do_not_advance_state() {
        let mut ids = MessageIdAllocator::new();
        assert_eq!(ids.next(-1, 0), Err(ServiceError::InvalidTime));
        assert_eq!(ids.last(), 0);
        assert!(ids.next(i64::MAX, 0).is_err());
        assert_eq!(ids.last(), 0);
    }

    #[test]
    fn id_vector_codecs_use_boxed_vectors_and_round_trip() -> Result<(), ServiceError> {
        fn check(
            constructor: u32,
            encoded: Vec<u8>,
            decode: fn(&[u8]) -> Result<Vec<i64>, ServiceError>,
            expected: &[i64],
        ) -> Result<(), ServiceError> {
            assert_eq!(&encoded[..4], &constructor.to_le_bytes());
            assert_eq!(&encoded[4..8], &TL_VECTOR_CONSTRUCTOR_ID.to_le_bytes());
            assert_eq!(&encoded[8..12], &(expected.len() as i32).to_le_bytes());
            assert_eq!(decode(&encoded)?, expected.to_vec());
            Ok(())
        }

        let ids = vec![4, 8, 12];
        check(
            MSGS_ACK_CONSTRUCTOR_ID,
            encode_msgs_ack(&ids)?,
            decode_msgs_ack,
            &ids,
        )?;
        check(
            MSGS_STATE_REQ_CONSTRUCTOR_ID,
            encode_msgs_state_req(&ids)?,
            decode_msgs_state_req,
            &ids,
        )?;
        check(
            MSG_RESEND_REQ_CONSTRUCTOR_ID,
            encode_msg_resend_req(&ids)?,
            decode_msg_resend_req,
            &ids,
        )?;
        assert_eq!(decode_msgs_ack(&encode_msgs_ack(&[])?)?, Vec::new());
        let max_ids = vec![4; MAX_SERVICE_IDS];
        let encoded = encode_msgs_ack(&max_ids)?;
        assert_eq!(encoded.len(), 12 + MAX_SERVICE_IDS * 8);
        assert_eq!(decode_msgs_ack(&encoded)?, max_ids);
        Ok(())
    }

    #[test]
    fn id_vectors_reject_bad_counts_ids_and_trailing_bytes() -> Result<(), ServiceError> {
        let mut encoded = encode_msgs_ack(&[4])?;
        encoded.push(0);
        assert_eq!(
            decode_msgs_ack(&encoded),
            Err(ServiceError::Tl(TlError::TrailingBytes))
        );

        let mut writer = Writer::new();
        writer.write_u32(MSGS_ACK_CONSTRUCTOR_ID)?;
        writer.write_u32(TL_VECTOR_CONSTRUCTOR_ID)?;
        writer.write_vector_length(MAX_SERVICE_IDS + 1)?;
        assert_eq!(
            decode_msgs_ack(&writer.into_inner()),
            Err(ServiceError::TooManyIds)
        );

        let mut writer = Writer::new();
        writer.write_u32(MSGS_ACK_CONSTRUCTOR_ID)?;
        writer.write_u32(TL_VECTOR_CONSTRUCTOR_ID)?;
        writer.write_vector_length(1)?;
        writer.write_i64(0)?;
        assert_eq!(
            decode_msgs_ack(&writer.into_inner()),
            Err(ServiceError::InvalidMessageId)
        );
        assert_eq!(encode_msgs_ack(&[0]), Err(ServiceError::InvalidMessageId));
        Ok(())
    }

    #[test]
    fn ack_batch_flushes_at_count_and_time_thresholds() -> Result<(), ServiceError> {
        let mut batcher = AckBatcher::new(1, 0)?;
        for index in 0..(DEFAULT_ACK_BATCH_SIZE - 1) {
            let update = batcher.push(1, (index as i64 + 1) * 4, 1, 0)?;
            assert!(!update.session_changed);
            assert!(update.batch.is_none());
        }
        let update = batcher.push(1, DEFAULT_ACK_BATCH_SIZE as i64 * 4, 1, 0)?;
        let batch = update.batch.expect("count threshold must flush");
        assert_eq!(batch.session_id, 1);
        assert_eq!(
            batch.msg_ids,
            (1..=DEFAULT_ACK_BATCH_SIZE as i64)
                .map(|v| v * 4)
                .collect::<Vec<_>>()
        );
        assert!(batcher.is_empty());

        assert!(batcher.push(1, 100, 1, 0)?.batch.is_none());
        assert!(batcher.flush_due(1_999).is_none());
        let batch = batcher.flush_due(2_000).expect("time threshold must flush");
        assert_eq!(batch.session_id, 1);
        assert_eq!(batch.msg_ids, vec![100]);
        assert!(batcher.flush_due(4_000).is_none());
        Ok(())
    }

    #[test]
    fn ack_interval_starts_at_the_first_pending_id_after_idle() -> Result<(), ServiceError> {
        let mut batcher = AckBatcher::with_config(1, 0, 10, 2_000)?;
        assert!(batcher.push(1, 40, 1, 100_000)?.batch.is_none());
        assert!(batcher.flush_due(101_999).is_none());
        let batch = batcher
            .flush_due(102_000)
            .expect("idle period must not flush early");
        assert_eq!(batch.msg_ids, vec![40]);
        Ok(())
    }

    #[test]
    fn ack_batch_ignores_even_seqno_and_is_session_scoped() -> Result<(), ServiceError> {
        let mut batcher = AckBatcher::new(10, 0)?;
        assert!(batcher.push(10, 4, 2, 0)?.batch.is_none());
        assert!(batcher.is_empty());
        assert!(batcher.push(10, 4, 1, 0)?.batch.is_none());
        assert!(batcher.push(10, 8, 1, 10)?.batch.is_none());
        // Even a no-ACK message in a new session discards old-session ACKs,
        // but does not add a new ID to the queue.
        let update = batcher.push(20, 12, 2, 20)?;
        assert!(update.session_changed);
        assert!(update.batch.is_none());
        assert_eq!(batcher.session_id(), 20);
        assert!(batcher.is_empty());
        assert!(batcher.push(20, 12, 1, 20)?.batch.is_none());
        assert_eq!(batcher.pending_len(), 1);
        let batch = batcher.take_batch(30).expect("piggyback batch");
        assert_eq!(batch.session_id, 20);
        assert_eq!(batch.msg_ids, vec![12]);
        assert!(batcher.is_empty());
        Ok(())
    }

    #[test]
    fn service_ack_path_rejects_unknown_constructors_without_mutation() -> Result<(), ServiceError>
    {
        let mut batcher = AckBatcher::new(1, 0)?;
        assert!(
            batcher
                .push_service(1, 4, RPC_RESULT_CONSTRUCTOR_ID, 1, 0)?
                .batch
                .is_none()
        );
        assert_eq!(
            batcher.push_service(1, 8, 0x1234_5678, 1, 0),
            Err(ServiceError::UnsupportedConstructor(0x1234_5678))
        );
        assert_eq!(batcher.pending_len(), 1);
        assert_eq!(
            batcher.push_service(1, 12, 0x1234_5678, -1, 0),
            Err(ServiceError::InvalidSeqNo)
        );
        assert_eq!(batcher.pending_len(), 1);
        Ok(())
    }

    #[test]
    fn service_ack_exceptions_override_parity() -> Result<(), ServiceError> {
        let mut batcher = AckBatcher::new(1, 0)?;
        // ping is explicitly no-ACK even though its seq_no is odd.
        assert!(
            batcher
                .push_service(1, 4, PING_CONSTRUCTOR_ID, 1, 0)?
                .batch
                .is_none()
        );
        assert!(batcher.is_empty());

        // new_session_created is explicitly ACK-required even with even seq_no.
        assert!(
            batcher
                .push_service(1, 8, NEW_SESSION_CREATED_CONSTRUCTOR_ID, 2, 0)?
                .batch
                .is_none()
        );
        assert_eq!(batcher.pending_len(), 1);
        let batch = batcher.take_batch(1).expect("mandatory ACK");
        assert_eq!(batch.msg_ids, vec![8]);

        // rpc_result likewise requires an ACK independently of parity.
        assert!(
            batcher
                .push_service(1, 12, RPC_RESULT_CONSTRUCTOR_ID, 2, 0)?
                .batch
                .is_none()
        );
        assert_eq!(batcher.pending_len(), 1);
        Ok(())
    }

    #[test]
    fn ack_batch_validates_configuration_and_ids() {
        assert_eq!(
            AckBatcher::new(0, 0).err(),
            Some(ServiceError::InvalidConfiguration)
        );
        assert_eq!(
            AckBatcher::with_config(1, 0, 0, 2_000).err(),
            Some(ServiceError::InvalidConfiguration)
        );
        assert_eq!(
            AckBatcher::with_config(1, 0, 16, 0).err(),
            Some(ServiceError::InvalidConfiguration)
        );
        let mut batcher = AckBatcher::new(1, 0).unwrap();
        assert_eq!(batcher.push(0, 4, 1, 0), Err(ServiceError::InvalidSession));
        assert_eq!(
            batcher.push(1, 0, 1, 0),
            Err(ServiceError::InvalidMessageId)
        );
        assert_eq!(batcher.push(1, 4, -1, 0), Err(ServiceError::InvalidSeqNo));
    }

    #[test]
    fn bad_message_codecs_round_trip_and_reject_trailing_data() -> Result<(), ServiceError> {
        let notification = BadMsgNotification::new(4, 1, 20)?;
        let encoded = encode_bad_msg_notification(&notification)?;
        assert_eq!(decode_bad_msg_notification(&encoded)?, notification);
        let mut trailing = encoded;
        trailing.push(0);
        assert_eq!(
            decode_bad_msg_notification(&trailing),
            Err(ServiceError::Tl(TlError::TrailingBytes))
        );

        let salt = BadServerSalt::new(8, 2, 48, 99)?;
        let encoded = encode_bad_server_salt(&salt)?;
        assert_eq!(decode_bad_server_salt(&encoded)?, salt);
        assert!(BadMsgNotification::new(0, 1, 20).is_err());
        assert!(BadMsgNotification::new(4, -1, 20).is_err());
        Ok(())
    }

    #[test]
    fn bad_message_actions_cover_master_prompt_codes() -> Result<(), ServiceError> {
        assert_eq!(
            plan_bad_message(&BadMsgNotification::new(4, 1, 16)?)?,
            BadMessageAction::SynchronizeTimeAndResend
        );
        assert_eq!(
            plan_bad_message(&BadMsgNotification::new(4, 1, 17)?)?,
            BadMessageAction::SynchronizeTimeAndNewSession
        );
        for code in [18, 19, 34, 35] {
            assert_eq!(
                plan_bad_message(&BadMsgNotification::new(4, 1, code)?)?,
                BadMessageAction::ResetSession
            );
        }
        assert_eq!(
            plan_bad_message(&BadMsgNotification::new(4, 1, 20)?)?,
            BadMessageAction::Resend
        );
        for code in [32, 33] {
            assert_eq!(
                plan_bad_message(&BadMsgNotification::new(4, 1, code)?)?,
                BadMessageAction::NewSession
            );
        }
        assert_eq!(
            plan_bad_message(&BadMsgNotification::new(4, 1, 48)?)?,
            BadMessageAction::UpdateSaltRequired
        );
        assert_eq!(
            plan_bad_message(&BadMsgNotification::new(4, 1, 64)?)?,
            BadMessageAction::SplitContainerAndResendOnce
        );
        assert_eq!(
            plan_bad_message(&BadMsgNotification::new(4, 1, 999)?),
            Err(ServiceError::UnsupportedBadMessageCode(999))
        );

        let salt = BadServerSalt::new(4, 1, 48, 99)?;
        assert_eq!(
            plan_bad_server_salt(&salt, true)?,
            BadServerSaltAction::UpdateSaltAndResend(99)
        );
        assert_eq!(
            plan_bad_server_salt(&salt, false)?,
            BadServerSaltAction::Ignore
        );
        assert_eq!(
            plan_bad_server_salt(&BadServerSalt::new(4, 1, 20, 99)?, true),
            Err(ServiceError::UnsupportedBadMessageCode(20))
        );
        Ok(())
    }

    #[test]
    fn resend_budget_is_bounded() -> Result<(), ServiceError> {
        let mut budget = ResendBudget::new(1)?;
        assert_eq!(budget.remaining(), 1);
        budget.consume()?;
        assert_eq!(budget.remaining(), 0);
        assert_eq!(budget.consume(), Err(ServiceError::RetryLimitExceeded));
        assert_eq!(
            ResendBudget::new(0).err(),
            Some(ServiceError::InvalidConfiguration)
        );
        Ok(())
    }

    #[test]
    fn bad_message_resend_budget_enforces_one_attempt_for_code_64() -> Result<(), ServiceError> {
        let notification = BadMsgNotification::new(4, 1, 64)?;
        let mut budget = ResendBudget::for_bad_message(&notification)?;
        assert_eq!(budget.remaining(), 1);
        budget.consume()?;
        assert_eq!(budget.consume(), Err(ServiceError::RetryLimitExceeded));

        for code in [16, 20, 48] {
            let notification = BadMsgNotification::new(4, 1, code)?;
            assert_eq!(ResendBudget::for_bad_message(&notification)?.remaining(), 1);
        }
        for code in [17, 18, 32] {
            let notification = BadMsgNotification::new(4, 1, code)?;
            assert_eq!(
                ResendBudget::for_bad_message(&notification).err(),
                Some(ServiceError::InvalidConfiguration)
            );
        }
        Ok(())
    }
}
